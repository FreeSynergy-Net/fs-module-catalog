# Changelog

Version = tag (number scheme 0.N.x: appending = x, a break = N). No tag is set by the work branch.

## 0.1.0

### English

- Source addresses: only `https` unless the program allows more (`AddressPolicy`), checked when a source is added, when the list is loaded and right before the clone. Every spelling of one repository counts as one, for the list and for the memory of serials. A list with a forbidden or repeated entry is not loaded.
- `showable`: a screenshot is shown only with an `https` address, a SHA-256 and a licence; otherwise it is withheld with the reason (`Withheld`).
- Trust objects `openpgp-catalog` and `tuf`, and the crate `fs-signing-openpgp` with the verifier `openpgp-detached` (over fs-lib-signature). Everything fails closed. `tuf` refuses always, also with a root: it cannot check yet.
- First version: catalog sources and the memory of accepted serials (moved from fs-packages, the memory now also keeps the SHA-256 and reads the old `serials.toml`), the Git delivery of a source, and `CatalogReader`, the one flow that reads a signed catalog. It fails closed.
- Written with the help of Claude (Anthropic).

### Deutsch

- Quelladressen: nur `https`, solange das Programm nicht mehr erlaubt (`AddressPolicy`), geprüft beim Hinzufügen, beim Laden der Liste und direkt vor dem Klonen. Jede Schreibweise eines repository zählt als eine, für die Liste und für das Gedächtnis der Seriennummern. Eine Liste mit verbotenem oder doppeltem Eintrag wird nicht geladen.
- `showable`: ein screenshot wird nur mit `https`-Adresse, SHA-256 und Lizenz gezeigt; sonst wird er mit Grund zurückgehalten (`Withheld`).
- Vertrauensobjekte `openpgp-catalog` und `tuf` und die crate `fs-signing-openpgp` mit dem Verifier `openpgp-detached` (über fs-lib-signature). Im Zweifel nein. `tuf` lehnt immer ab, auch mit Wurzel: es kann noch nicht prüfen.
- Erste Fassung: Katalog-Quellen und das Gedächtnis der angenommenen Seriennummern (aus fs-packages verschoben, das Gedächtnis hält jetzt auch den SHA-256 und liest die alte `serials.toml`), die Git-Lieferung einer Quelle und `CatalogReader`, der eine Ablauf, der einen signierten Katalog liest. Im Zweifel nein.
- Geschrieben mit Hilfe von Claude (Anthropic).
