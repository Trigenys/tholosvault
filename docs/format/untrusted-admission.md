# Untrusted archive admission — first hardening increment

Source revision 4c2529c; reuse the existing parser rather than create a second
format implementation for Virtual Learn. Format v0/v1 bytes unchanged.

- The file table count was used for Vec::with_capacity before checking its
  plausibility against available bytes. Reject count > table length / 46,
  use fallible reservation and checked reference multiplication. Apply the
  same fallible allocation to chunk and hash tables.
- Regression tests use impossible counts and truncated references without
  allocating the claimed payload. No new dependencies.

Sources: [Rust Vec/try_reserve](https://doc.rust-lang.org/std/vec/struct.Vec.html),
[RFC 8878](https://www.rfc-editor.org/rfc/rfc8878.html),
[memmap2 safety](https://docs.rs/memmap2/latest/memmap2/struct.Mmap.html).
This change is necessary but insufficient for untrusted ingestion. Next:
caller-provided archive/table/chunk/expanded-byte limits *before* decode or
allocation; bounded zstd window and exact frame; immutable private snapshot
before mmap (mmap is not a security sandbox); cache scope per archive identity;
reject inconsistent sections, integer overflow and malformed parity before
repair; fuzz corpus and differential tests. Keep repair separate from admission.
Virtual Learn must verify TUF and SHA-256 independently of BLAKE3/Merkle/CRC.
Do not claim hostile-input qualification, v1 publication or product adoption.
