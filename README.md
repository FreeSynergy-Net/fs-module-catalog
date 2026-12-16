# fs-module-catalog

The catalog module: where descriptions come from, what was accepted from each source, and the one flow that reads a signed catalog over the contracts of `fs-kernel-catalogs`.

- Sources: `SourceRepository`, `FileSources`, the built-in reference source <https://github.com/FreeSynergy-Net/Catalog> (can be switched off, never removed).
- Memory: `SerialMemory`, `FileSerials` (serial and SHA-256 per source address; only moves forward).
- `CatalogReader`: deliver, size limit, `claims`, every demanded `SourceTrust` vouches, rollback/fork/expiry (`freshness` of the contract, one clock handed in by the caller), `read`, remember. It fails closed. A remembered serial without a hash is no floor: the source counts as first contact and `Accepted::unhashed` says so.
- `Delivery`, `GitDelivery`: a shallow clone per source, never half there.
- Trust objects behind `SourceTrust`: `openpgp-catalog` (detached signature, then rollback, fork, expiry) and `tuf`. `standard_trust` demands `tuf` as soon as a TUF root is configured. `tuf` does not check anything yet and refuses: the contract cannot hand in the TUF metadata files.
- The OpenPGP objects (`openpgp-catalog`, the verifier `openpgp-detached`) live in the repository `fs-signing-openpgp`, a wrapper of `fs-lib-signature`; this module has no OpenPGP code.

The crate `fs-catalog-service` serves the module: forms `rows` (scope `source` or `entry`, search `catalog.search`), `tiles` (the entries, same search) and `single-record`, commands `source.add/enable/remove/refresh` (a person only; `refresh` without a source reads every switched-on one) and `schedule.set/off` (read by itself every so many hours, days or months; off until answered), records in `fs-objects`.

Not here: signature code of its own, file formats, downloading or installing packages.

Not released and not published.

Pattern: Repository + Template method. Standard of the catalog format: AppStream (freedesktop). Licence: MIT OR Apache-2.0. Claude (Anthropic) helped write this code.
