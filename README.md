# fs-module-catalog

The catalog module: where descriptions come from, what was accepted from each source, and the one flow that reads a signed catalog over the contracts of `fs-kernel-catalogs`.

- Sources: `SourceRepository`, `FileSources`, the built-in reference source <https://github.com/FreeSynergy-Net/Catalog> (can be switched off, never removed).
- Memory: `SerialMemory`, `FileSerials` (serial and SHA-256 per source address; only moves forward).
- `CatalogReader`: deliver, size limit, `claims`, every demanded `SourceTrust` vouches, rollback/fork/expiry, `read`, remember. It fails closed.
- `Delivery`, `GitDelivery`: a shallow clone per source, never half there.

Not here: trust objects and signature code, file formats, downloading or installing packages, commands and forms.

Not released and not published. The contract crates are not on `main` yet: `Cargo.toml` points to a local checkout, so a CI run cannot build this branch.

Pattern: Repository + Template method. Standard of the catalog format: AppStream (freedesktop). Licence: MIT OR Apache-2.0. Claude (Anthropic) helped write this code.
