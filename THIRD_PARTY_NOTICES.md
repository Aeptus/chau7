## Third-Party Notices

This repository contains third-party code and third-party-derived code that is shipped or maintained as part of Chau7.

The [Apple Silicon dependency inventory](apps/chau7-next/resources/licenses/dependencies.txt) lists package versions, source references and license texts. The macOS bundle ships the same file under `Contents/Resources/licenses/`. Review it whenever the production Cargo tree or either Go helper changes.

### Ondine / native Mermaid previews

Chau7 links the MIT-licensed Rust compiler from <https://github.com/wevm/ondine>, pinned to commit `6a1586e5af980e67c104239593ae931837157b8b`. Ondine contains MIT-licensed code derived from Pele by kepano (<https://github.com/obsidianmd/pele>).

The upstream licenses and revision record are preserved in `apps/chau7-next/resources/licenses/ondine/` and copied to `Contents/Resources/licenses/ondine/` when packaging the native app. No JavaScript renderer is bundled.

### qrcodegen / QR pairing

Chau7 uses Project Nayuki’s MIT-licensed `qrcodegen` 1.8.0 to generate pairing codes locally (<https://www.nayuki.io/page/qr-code-generator-library>). Its upstream license is preserved in `apps/chau7-next/resources/licenses/qrcodegen/LICENSE-MIT` and shipped in `Contents/Resources/licenses/qrcodegen/LICENSE-MIT`.

### GPUI and modified platform packages

The macOS app includes modified Apache-2.0 code from gpui-pre, gpui-pre-apple and gpui-pre-macos. See [the vendor records](apps/chau7-next/vendor/README.md) for the upstream versions, checksums and modifications. The app includes the licenses and records under `Contents/Resources/licenses/gpui/`.

### option-ext

The Rust app depends on [option-ext 0.2.0](https://crates.io/crates/option-ext/0.2.0), distributed under the [Mozilla Public License 2.0](https://mozilla.org/MPL/2.0/). The [unmodified source archive](https://crates.io/api/v1/crates/option-ext/0.2.0/download) is available from crates.io.
