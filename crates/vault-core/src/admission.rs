//! Profil d'admission strict, sans mmap, montage, cache ni réparation.
//! Le consommateur fournit une tranche immuable déjà bornée et authentifiée.
//! Ce module ne vérifie ni signature ni provenance et ne publie aucun fichier.

use std::io::Write;

use crate::codec::{self, DecodeLimits};
use crate::error::{Error, Result};
use crate::format::{self, Header, Trailer, HEADER_LEN, TRAILER_COPIES, TRAILER_LEN};
use crate::merkle;
use crate::reader::{parse_archive_tables, ArchiveTables, FileEntry};

/// Budgets explicites du consommateur ; pas de valeur par défaut implicite.
#[derive(Debug, Clone, Copy)]
pub struct AdmissionLimits {
    pub archive_bytes: u64,
    pub table_bytes: u64,
    pub parity_bytes: u64,
    pub files: u64,
    pub chunks: u64,
    pub references: u64,
    pub path_bytes: usize,
    pub file_bytes: u64,
    pub expanded_bytes: u64,
    pub decode: DecodeLimits,
}

fn invalid(detail: &'static str) -> Error {
    Error::MalformedSection {
        section: "admission",
        detail: detail.to_string(),
    }
}

fn require(ok: bool, detail: &'static str) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(invalid(detail))
    }
}

fn end(start: u64, len: u64) -> Result<u64> {
    start
        .checked_add(len)
        .ok_or_else(|| invalid("dépassement arithmétique"))
}

fn take<'a>(input: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
    require(n <= input.len(), "table tronquée")?;
    let (a, b) = input.split_at(n);
    *input = b;
    Ok(a)
}

/// Vérifier les tailles et les références cumulées avant les allocations du
/// parseur commun. La structure des entrées reste définie par le format existant.
fn preflight_files(mut input: &[u8], count: u64, limits: AdmissionLimits) -> Result<()> {
    let mut total_refs = 0u64;
    let mut total_bytes = 0u64;
    require(
        count <= (input.len() / 46) as u64,
        "nombre de fichiers impossible",
    )?;
    for _ in 0..count {
        let path_len = u16::from_le_bytes(take(&mut input, 2)?.try_into().unwrap()) as usize;
        require(
            path_len > 0 && path_len <= limits.path_bytes,
            "budget chemin",
        )?;
        let path = std::str::from_utf8(take(&mut input, path_len)?)
            .map_err(|_| invalid("chemin non UTF-8"))?;
        require(
            path.split('/').all(crate::path::is_valid_component),
            "chemin refusé",
        )?;
        let size = u64::from_le_bytes(take(&mut input, 8)?.try_into().unwrap());
        require(size <= limits.file_bytes, "budget fichier")?;
        total_bytes = end(total_bytes, size)?;
        require(total_bytes <= limits.expanded_bytes, "budget étendu")?;
        take(&mut input, 32)?;
        let refs = u32::from_le_bytes(take(&mut input, 4)?.try_into().unwrap());
        total_refs = end(total_refs, u64::from(refs))?;
        require(total_refs <= limits.references, "budget références")?;
        let bytes = (refs as usize)
            .checked_mul(4)
            .ok_or_else(|| invalid("taille références"))?;
        take(&mut input, bytes)?;
    }
    require(
        input.is_empty(),
        "octets excédentaires dans la table fichiers",
    )
}

/// Vue privée et immuable : le chemin historique Archive n'est pas modifié.
/// Aucune lecture de fichier source n'est réalisée ici.
pub struct BoundedArchive<'a> {
    bytes: &'a [u8],
    tables: ArchiveTables,
    limits: AdmissionLimits,
}

impl<'a> BoundedArchive<'a> {
    /// Ouvre exclusivement le profil canonique du writer courant.
    /// Les deux trailers doivent être valides et identiques. La section de
    /// parité éventuelle est opaque et bornée ; aucune tentative de réparation.
    pub fn open(bytes: &'a [u8], limits: AdmissionLimits) -> Result<Self> {
        require(bytes.len() as u64 <= limits.archive_bytes, "budget archive")?;
        require(
            bytes.len() >= HEADER_LEN + TRAILER_LEN * TRAILER_COPIES,
            "archive trop courte",
        )?;
        let header = Header::decode(&bytes[..HEADER_LEN])?;
        require(
            header.codec_id == codec::CODEC_ZSTD
                && header.flags == 0
                && header.dict_id == [0; 32]
                && header.chunk_min > 0
                && header.chunk_min <= header.chunk_avg
                && header.chunk_avg <= header.chunk_max
                && header.chunk_max as usize <= limits.decode.max_output,
            "profil codec ou découpage refusé",
        )?;
        let body_end = bytes.len() - TRAILER_LEN * TRAILER_COPIES;
        let trailer = Trailer::decode(&bytes[body_end..body_end + TRAILER_LEN])
            .ok_or(Error::NoValidTrailer)?;
        require(
            Trailer::decode(&bytes[body_end + TRAILER_LEN..]) == Some(trailer),
            "trailers incohérents",
        )?;
        require(
            trailer.file_count <= limits.files
                && trailer.chunk_count <= limits.chunks
                && trailer.chunk_count <= u64::from(u32::MAX)
                && trailer.parity_len <= limits.parity_bytes,
            "budget métadonnées",
        )?;
        let tables_len = end(
            end(trailer.chunk_index_len, trailer.file_table_len)?,
            trailer.hash_table_len,
        )?;
        require(tables_len <= limits.table_bytes, "budget tables")?;
        require(
            end(HEADER_LEN as u64, trailer.data_len)? == trailer.chunk_index_off
                && end(trailer.chunk_index_off, trailer.chunk_index_len)? == trailer.file_table_off
                && end(trailer.file_table_off, trailer.file_table_len)? == trailer.hash_table_off
                && end(
                    end(trailer.hash_table_off, trailer.hash_table_len)?,
                    trailer.parity_len,
                )? == body_end as u64,
            "disposition non contiguë",
        )?;
        require(
            trailer
                .chunk_count
                .checked_mul(format::CHUNK_ENTRY_LEN as u64)
                == Some(trailer.chunk_index_len)
                && trailer
                    .chunk_count
                    .checked_mul(format::HASH_ENTRY_LEN as u64)
                    == Some(trailer.hash_table_len),
            "longueur des tables incohérente",
        )?;
        // Les offsets ordonnés et bornés ci-dessus tiennent tous dans usize.
        let chunk_bytes = &bytes[trailer.chunk_index_off as usize..trailer.file_table_off as usize];
        let file_bytes = &bytes[trailer.file_table_off as usize..trailer.hash_table_off as usize];
        let hash_bytes =
            &bytes[trailer.hash_table_off as usize..(body_end - trailer.parity_len as usize)];
        let mut next = HEADER_LEN as u64;
        for entry in chunk_bytes.chunks_exact(format::CHUNK_ENTRY_LEN) {
            let off = format::u64_at(entry, 0);
            let clen = format::u32_at(entry, 8);
            let len = format::u32_at(entry, 12);
            require(
                off == next
                    && clen > 0
                    && len > 0
                    && clen as usize <= limits.decode.max_compressed
                    && len <= header.chunk_max
                    && len as usize <= limits.decode.max_output,
                "disposition ou budget morceau",
            )?;
            next = end(next, u64::from(clen))?;
        }
        require(next == trailer.chunk_index_off, "couverture des frames")?;
        preflight_files(file_bytes, trailer.file_count, limits)?;
        let tables = parse_archive_tables(&trailer, chunk_bytes, file_bytes, hash_bytes)?;
        // Vérifier la correspondance de la table de hachage avec l'index.
        for (hash, index) in &tables.hash_table {
            require(
                tables.chunks[*index as usize].hash == *hash,
                "hachage index incohérent",
            )?;
        }
        // Les racines décrivent l'ordre des références, pas seulement la
        // présence de morceaux. Aucune allocation proportionnelle aux feuilles.
        for file in &tables.files {
            let root = merkle::merkle_root_iter(
                file.chunks.iter().map(|&i| tables.chunks[i as usize].hash),
            );
            require(root == Some(file.root), "racine de fichier incohérente")?;
        }
        let root = merkle::merkle_root_iter(
            tables
                .files
                .iter()
                .map(|f| merkle::file_leaf(&f.path, f.size, &f.root)),
        );
        require(root == Some(trailer.archive_root), "racine archive incohérente")?;
        Ok(Self {
            bytes,
            tables,
            limits,
        })
    }

    pub fn files(&self) -> &[FileEntry] {
        &self.tables.files
    }

    /// Lit un morceau borné, sans cache partagé. La sortie appartient à l'appelant.
    pub fn read_chunk(&self, index: u32) -> Result<Vec<u8>> {
        let c = self
            .tables
            .chunks
            .get(index as usize)
            .ok_or_else(|| invalid("morceau absent"))?;
        let start = c.offset as usize;
        let frame = &self.bytes[start..start + c.compressed_len as usize];
        let data = codec::decompress_bounded(frame, c.len as usize, index, self.limits.decode)?;
        let actual = merkle::chunk_id(&data);
        if actual != c.hash {
            return Err(Error::ChunkMismatch {
                index,
                expected: merkle::to_hex(&c.hash),
                actual: merkle::to_hex(&actual),
            });
        }
        Ok(data)
    }

    /// Uniquement vers un sink privé temporaire. Une erreur peut laisser un
    /// préfixe écrit ; le consommateur doit vérifier l'identité SHA-256 exacte
    /// avant publication et abandonner le sink si une erreur survient.
    pub fn write_file_to<W: Write + ?Sized>(&self, file: usize, out: &mut W) -> Result<u64> {
        let f = self
            .tables
            .files
            .get(file)
            .ok_or_else(|| invalid("fichier absent"))?;
        let mut total = 0u64;
        for &idx in &f.chunks {
            let data = self.read_chunk(idx)?;
            total = end(total, data.len() as u64)?;
            require(total <= f.size, "taille de sortie")?;
            out.write_all(&data).map_err(Error::Output)?;
        }
        require(total == f.size, "taille de sortie")?;
        Ok(total)
    }
}
