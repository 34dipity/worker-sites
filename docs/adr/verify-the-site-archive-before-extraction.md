---
date: 2026-12-26
status: proposed
---

# Verify the site archive before extraction

## Context

The [shared publisher](publish-verified-static-artifacts.md) receives one artifact ID.
The [download action](https://github.com/actions/download-artifact/tree/v8.0.2) extracts ZIP entries through a deprecated Node.js buffer constructor.
The publisher read two files and ignored extra entries.
It imposed no size limit on the site archive or checksum.

## Decision

Check the artifact digest with the download action and skip automatic extraction.
Have the Rust publisher verify the ZIP headers and read the site archive and its checksum into fixed paths.
Keep provenance checks before unpacking the site.

## Alternatives

Automatic extraction avoids a ZIP dependency but accepts paths outside the two expected names.
Changing the upload format would require coordinating every caller.

## Consequences

The publisher maintains a [ZIP reader](https://docs.rs/zip/9.10.1/zip/read/struct.ZipArchive.html) and rejects extra files.
Callers keep the same workflow inputs and permissions.
Before updating the workflow reference, upload exactly two regular files at the ZIP root.
Keep `website-candidate.tar` between 1 byte and 128 MiB and `website-candidate.sha256` between 1 and 128 bytes.

## Confirmation

Compare both files with verified deployment artifacts.
Reject unexpected entries, inconsistent headers, and invalid checksums before loading credentials.
Revisit extraction if the download action can enforce the file names and avoid deprecated APIs.
