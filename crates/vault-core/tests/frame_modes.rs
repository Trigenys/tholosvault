//! TV-RD-013 (`FrameId` et descripteur de codec dans le sidecar) et TV-RD-017
//! (modes exact/content/rebake) sur de vraies archives.

mod common;

use std::fs;

use vault_core::manifest::CodecDescriptor;
use vault_core::repair_mode::{check_outcome, ModeError};
use vault_core::{codec, Archive, ExactId, Manifest, PackOptions, RepairMode, Requirement};

fn opts(level: i32) -> PackOptions {
    PackOptions {
        level,
        ..PackOptions::default()
    }
}

#[test]
fn frame_ids_are_stable_on_identical_pack() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src");
    common::fixture(&src);
    let (a, _) = common::pack_with(&src, "a.tholos", &opts(15));
    let (b, _) = common::pack_with(&src, "b.tholos", &opts(15));
    let ma = Manifest::from_archive(&Archive::open(&a).unwrap()).unwrap();
    let mb = Manifest::from_archive(&Archive::open(&b).unwrap()).unwrap();

    assert!(ma.frame_hashes.as_ref().is_some_and(|f| !f.is_empty()));
    assert_eq!(ma.frame_hashes, mb.frame_hashes);
    assert_eq!(ma.encode().unwrap(), mb.encode().unwrap());
    let c = ma.codec.expect("descripteur de codec");
    assert_eq!(
        c,
        CodecDescriptor {
            codec_id: codec::CODEC_ZSTD,
            level: 15,
            version: codec::zstd_version(),
            dict_id: [0; 32],
        }
    );
    assert!(c.is_local_encoder());
    // Sidecar relu : descripteur conservé.
    let back = Manifest::decode(&ma.encode().unwrap()).unwrap();
    assert_eq!(back.codec, Some(c));
    // Pack identique : octets identiques, donc même identité exacte.
    assert_eq!(ExactId::of_file(&a).unwrap(), ExactId::of_file(&b).unwrap());
}

#[test]
fn same_chunk_ids_do_not_imply_same_frame_ids() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src");
    common::fixture(&src);
    let (a, _) = common::pack_with(&src, "a.tholos", &opts(15));
    let (b, _) = common::pack_with(&src, "b.tholos", &opts(1));
    let ma = Manifest::from_archive(&Archive::open(&a).unwrap()).unwrap();
    let mb = Manifest::from_archive(&Archive::open(&b).unwrap()).unwrap();

    assert_eq!(ma.archive.root, mb.archive.root, "racine de contenu");
    assert_eq!(ma.chunks, mb.chunks);
    assert_ne!(ma.frame_hashes, mb.frame_hashes);
    assert_ne!(ma.codec, mb.codec);
    // Le sidecar d'une archive ne décrit pas l'autre.
    assert!(ma.check_against(&Archive::open(&b).unwrap()).is_err());
}

#[test]
fn outcome_is_checked_according_to_mode() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src");
    common::fixture(&src);
    let (orig, _) = common::pack_with(&src, "orig.tholos", &opts(15));
    let (rebaked, _) = common::pack_with(&src, "rebake.tholos", &opts(3));
    let exact = Requirement::Exact(ExactId::of_file(&orig).unwrap());
    let root = *Archive::open(&orig).unwrap().archive_root();
    let content = Requirement::Content { root };

    // Copie octet pour octet : exacte.
    let copy = tmp.path().join("copie.tholos");
    fs::copy(&orig, &copy).unwrap();
    let id = check_outcome(RepairMode::Exact, &exact, &copy).unwrap();
    assert_eq!(Requirement::Exact(id), exact);

    // Critère d'acceptation : content refusé quand une racine exacte est exigée,
    // même si le résultat a les bons fichiers.
    for mode in [RepairMode::Content, RepairMode::Rebake] {
        assert!(matches!(
            check_outcome(mode, &exact, &rebaked),
            Err(ModeError::ExactRequired { .. })
        ));
    }
    assert!(matches!(
        check_outcome(RepairMode::Exact, &exact, &rebaked),
        Err(ModeError::ExactMismatch)
    ));

    // Exigence de contenu : la recuisson est acceptée, avec une nouvelle identité.
    let id = check_outcome(RepairMode::Rebake, &content, &rebaked).unwrap();
    assert_ne!(Requirement::Exact(id), exact);
    check_outcome(RepairMode::Content, &content, &copy).unwrap();

    // Autres fichiers : racine différente, refus.
    fs::write(src.join("ajout.txt"), b"nouveau").unwrap();
    let (other, _) = common::pack_with(&src, "autre.tholos", &opts(15));
    assert!(matches!(
        check_outcome(RepairMode::Content, &content, &other),
        Err(ModeError::RootMismatch { .. })
    ));
}

#[test]
fn corrupted_result_never_passes_a_content_check() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("src");
    common::fixture(&src);
    let (orig, _) = common::pack_with(&src, "orig.tholos", &opts(15));
    let a = Archive::open(&orig).unwrap();
    let root = *a.archive_root();
    let first = a.chunks()[0];
    drop(a);

    // Un octet de frame altéré : racine annoncée intacte, contenu faux.
    let mut bytes = fs::read(&orig).unwrap();
    bytes[first.offset as usize + first.compressed_len as usize / 2] ^= 0x55;
    let bad = tmp.path().join("bad.tholos");
    fs::write(&bad, &bytes).unwrap();
    let content = Requirement::Content { root };
    assert!(check_outcome(RepairMode::Content, &content, &bad).is_err());
    let exact = Requirement::Exact(ExactId::of_file(&orig).unwrap());
    assert!(matches!(
        check_outcome(RepairMode::Exact, &exact, &bad),
        Err(ModeError::ExactMismatch)
    ));
}
