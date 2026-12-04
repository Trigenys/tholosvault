//! Profil d'admission strict, sans mmap, montage, cache ni réparation.
//! Le consommateur fournit une tranche immuable déjà bornée et authentifiée.
//! Ce module ne vérifie ni signature ni provenance et ne publie aucun fichier.

use std::io::{Read, Seek, SeekFrom, Write};

use crate::codec::{self, DecodeLimits};
use crate::error::{Error, Result};
use crate::format::{self, Header, Trailer, HEADER_LEN, TRAILER_COPIES, TRAILER_LEN};
use crate::merkle;
use crate::reader::{parse_archive_tables, ArchiveTables, ChunkEntry, FileEntry};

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

// Contrat de disposition partagé entre les deux sources de lecture.
fn layout(
    archive_len: u64,
    header_bytes: &[u8],
    tail: &[u8],
    limits: AdmissionLimits,
) -> Result<(Header, Trailer)> {
    require(archive_len <= limits.archive_bytes, "budget archive")?;
    require(
        archive_len >= (HEADER_LEN + TRAILER_LEN * TRAILER_COPIES) as u64,
        "archive trop courte",
    )?;
    let header = Header::decode(header_bytes)?;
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
    let body_end = archive_len - (TRAILER_LEN * TRAILER_COPIES) as u64;
    require(
        tail.len() == TRAILER_LEN * TRAILER_COPIES,
        "taille trailers",
    )?;
    let trailer = Trailer::decode(&tail[..TRAILER_LEN]).ok_or(Error::NoValidTrailer)?;
    require(
        Trailer::decode(&tail[TRAILER_LEN..]) == Some(trailer),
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
            )? == body_end,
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
    Ok((header, trailer))
}

fn checked_tables(
    header: &Header,
    trailer: &Trailer,
    chunk_bytes: &[u8],
    file_bytes: &[u8],
    hash_bytes: &[u8],
    limits: AdmissionLimits,
) -> Result<ArchiveTables> {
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
    let tables = parse_archive_tables(trailer, chunk_bytes, file_bytes, hash_bytes)?;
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
        let root =
            merkle::merkle_root_iter(file.chunks.iter().map(|&i| tables.chunks[i as usize].hash));
        require(root == Some(file.root), "racine de fichier incohérente")?;
    }
    let root = merkle::merkle_root_iter(
        tables
            .files
            .iter()
            .map(|f| merkle::file_leaf(&f.path, f.size, &f.root)),
    );
    require(
        root == Some(trailer.archive_root),
        "racine archive incohérente",
    )?;
    Ok(tables)
}

fn decode_chunk(c: &ChunkEntry, frame: &[u8], index: u32, limits: DecodeLimits) -> Result<Vec<u8>> {
    let data = codec::decompress_bounded(frame, c.len as usize, index, limits)?;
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

fn read_region<R: Read + Seek>(source: &mut R, offset: u64, len: u64) -> Result<Vec<u8>> {
    let size = usize::try_from(len).map_err(|_| invalid("taille non représentable"))?;
    let mut buffer = Vec::new();
    buffer
        .try_reserve_exact(size)
        .map_err(|_| invalid("allocation lecture refusée"))?;
    buffer.resize(size, 0);
    require(
        source
            .seek(SeekFrom::Start(offset))
            .map_err(Error::Output)?
            == offset,
        "position source incohérente",
    )?;
    source.read_exact(&mut buffer).map_err(Error::Output)?;
    Ok(buffer)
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
        require(
            bytes.len() >= HEADER_LEN + TRAILER_LEN * TRAILER_COPIES,
            "archive trop courte",
        )?;
        let body_end = bytes.len() - TRAILER_LEN * TRAILER_COPIES;
        let (header, trailer) = layout(
            bytes.len() as u64,
            &bytes[..HEADER_LEN],
            &bytes[body_end..],
            limits,
        )?;
        // Les offsets ordonnés et bornés ci-dessus tiennent tous dans usize.
        let chunk_bytes = &bytes[trailer.chunk_index_off as usize..trailer.file_table_off as usize];
        let file_bytes = &bytes[trailer.file_table_off as usize..trailer.hash_table_off as usize];
        let hash_bytes =
            &bytes[trailer.hash_table_off as usize..(body_end - trailer.parity_len as usize)];
        let tables = checked_tables(
            &header,
            &trailer,
            chunk_bytes,
            file_bytes,
            hash_bytes,
            limits,
        )?;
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
        decode_chunk(c, frame, index, self.limits.decode)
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

/// Lecteur d'un snapshot privé seekable déjà authentifié et stabilisé par
/// l'appelant. Ne fournit pas de verrouillage, de SHA-256 ou de signature.
/// Le consommateur doit garantir l'immuabilité de la source pendant sa vie.
/// Seules les tables sont chargées à l'ouverture, puis une frame à la fois.
pub struct SnapshotArchive<R> {
    source: R,
    tables: ArchiveTables,
    limits: AdmissionLimits,
}

impl<R: Read + Seek> SnapshotArchive<R> {
    pub fn open(mut source: R, limits: AdmissionLimits) -> Result<Self> {
        let len = source.seek(SeekFrom::End(0)).map_err(Error::Output)?;
        require(len <= limits.archive_bytes, "budget archive")?;
        let tail_len = (TRAILER_LEN * TRAILER_COPIES) as u64;
        require(len >= HEADER_LEN as u64 + tail_len, "archive trop courte")?;
        let header_bytes = read_region(&mut source, 0, HEADER_LEN as u64)?;
        let tail = read_region(&mut source, len - tail_len, tail_len)?;
        let (header, trailer) = layout(len, &header_bytes, &tail, limits)?;
        let chunk = read_region(
            &mut source,
            trailer.chunk_index_off,
            trailer.chunk_index_len,
        )?;
        let files = read_region(&mut source, trailer.file_table_off, trailer.file_table_len)?;
        let hashes = read_region(&mut source, trailer.hash_table_off, trailer.hash_table_len)?;
        let tables = checked_tables(&header, &trailer, &chunk, &files, &hashes, limits)?;
        Ok(Self {
            source,
            tables,
            limits,
        })
    }

    pub fn files(&self) -> &[FileEntry] {
        &self.tables.files
    }

    pub fn read_chunk(&mut self, index: u32) -> Result<Vec<u8>> {
        let c = self
            .tables
            .chunks
            .get(index as usize)
            .ok_or_else(|| invalid("morceau absent"))?;
        read_snapshot_chunk(&mut self.source, c, index, self.limits.decode)
    }

    /// Sink temporaire privé uniquement. Le contrôle SHA-256 et la publication
    /// atomique du résultat restent de la responsabilité du consommateur.
    pub fn write_file_to<W: Write + ?Sized>(&mut self, file: usize, out: &mut W) -> Result<u64> {
        let f = self
            .tables
            .files
            .get(file)
            .ok_or_else(|| invalid("fichier absent"))?;
        let mut total = 0u64;
        for &idx in &f.chunks {
            let c = &self.tables.chunks[idx as usize];
            let data = read_snapshot_chunk(&mut self.source, c, idx, self.limits.decode)?;
            total = end(total, data.len() as u64)?;
            require(total <= f.size, "taille de sortie")?;
            out.write_all(&data).map_err(Error::Output)?;
        }
        require(total == f.size, "taille de sortie")?;
        Ok(total)
    }
}

fn read_snapshot_chunk<R: Read + Seek>(
    source: &mut R,
    c: &ChunkEntry,
    index: u32,
    limits: DecodeLimits,
) -> Result<Vec<u8>> {
    let frame = read_region(source, c.offset, u64::from(c.compressed_len))?;
    decode_chunk(c, &frame, index, limits)
}
