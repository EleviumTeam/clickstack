# Third-party dependency notices

ClickStack source is MIT-licensed. Cargo downloads the dependencies below;
their respective licenses apply to them. No third-party source or prebuilt
binary is vendored in this repository. Cargo.lock records the exact versions.
Consult the downloaded package sources for full license texts before
redistributing a compiled bundle.

| Package | Version | Declared license | Upstream |
| --- | --- | --- | --- |
| bitflags | 2.13.2 | MIT OR Apache-2.0 | [source](https://github.com/bitflags/bitflags) |
| block-buffer | 0.10.4 | MIT OR Apache-2.0 | [source](https://github.com/RustCrypto/utils) |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 | [source](https://github.com/rust-lang/cfg-if) |
| cpufeatures | 0.2.17 | MIT OR Apache-2.0 | [source](https://github.com/RustCrypto/utils) |
| crypto-common | 0.1.7 | MIT OR Apache-2.0 | [source](https://github.com/RustCrypto/traits) |
| digest | 0.10.7 | MIT OR Apache-2.0 | [source](https://github.com/RustCrypto/traits) |
| errno | 0.3.15 | MIT OR Apache-2.0 | [source](https://github.com/lambda-fairy/rust-errno) |
| fastrand | 2.5.0 | Apache-2.0 OR MIT | [source](https://github.com/smol-rs/fastrand) |
| generic-array | 0.14.7 | MIT | [source](https://github.com/fizyk20/generic-array.git) |
| getrandom | 0.4.3 | MIT OR Apache-2.0 | [source](https://github.com/rust-random/getrandom) |
| itoa | 1.0.19 | MIT OR Apache-2.0 | [source](https://github.com/dtolnay/itoa) |
| libc | 0.2.191 | MIT OR Apache-2.0 | [source](https://github.com/rust-lang/libc) |
| linux-raw-sys | 0.12.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [source](https://github.com/sunfishcode/linux-raw-sys) |
| memchr | 2.8.4 | Unlicense OR MIT | [source](https://github.com/BurntSushi/memchr) |
| once_cell | 1.21.4 | MIT OR Apache-2.0 | [source](https://github.com/matklad/once_cell) |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 | [source](https://github.com/dtolnay/proc-macro2) |
| quote | 1.0.47 | MIT OR Apache-2.0 | [source](https://github.com/dtolnay/quote) |
| r-efi | 6.0.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | [source](https://github.com/r-efi/r-efi) |
| rustix | 1.1.6 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | [source](https://github.com/bytecodealliance/rustix) |
| serde | 1.0.230 | MIT OR Apache-2.0 | [source](https://github.com/serde-rs/serde) |
| serde_core | 1.0.230 | MIT OR Apache-2.0 | [source](https://github.com/serde-rs/serde) |
| serde_derive | 1.0.230 | MIT OR Apache-2.0 | [source](https://github.com/serde-rs/serde) |
| serde_json | 1.0.157 | MIT OR Apache-2.0 | [source](https://github.com/serde-rs/json) |
| sha2 | 0.10.9 | MIT OR Apache-2.0 | [source](https://github.com/RustCrypto/hashes) |
| syn | 3.0.10 | MIT OR Apache-2.0 | [source](https://github.com/dtolnay/syn) |
| tempfile | 3.27.0 | MIT OR Apache-2.0 | [source](https://github.com/Stebalien/tempfile) |
| typenum | 1.20.1 | MIT OR Apache-2.0 | [source](https://github.com/paholg/typenum) |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | [source](https://github.com/dtolnay/unicode-ident) |
| version_check | 0.9.5 | MIT/Apache-2.0 | [source](https://github.com/SergioBenitez/version_check) |
| windows-link | 0.2.1 | MIT OR Apache-2.0 | [source](https://github.com/microsoft/windows-rs) |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 | [source](https://github.com/microsoft/windows-rs) |
| zmij | 1.0.23 | MIT | [source](https://github.com/dtolnay/zmij) |

## Optional Node team-memory adapter

`npm ci --ignore-scripts` downloads the following pinned packages. Their licenses
apply to those packages; package-lock.json retains exact versions and integrities.
No Node dependency source is vendored in the ClickStack source archive.

| Package | Version | Declared license | Upstream package |
| --- | --- | --- | --- |
| pg | 8.23.1 | MIT | [source](https://www.npmjs.com/package/pg/v/8.23.1) |
| pg-cloudflare | 1.4.1 | MIT | [source](https://www.npmjs.com/package/pg-cloudflare/v/1.4.1) |
| pg-connection-string | 2.14.1 | MIT | [source](https://www.npmjs.com/package/pg-connection-string/v/2.14.1) |
| pg-int8 | 1.0.1 | ISC | [source](https://www.npmjs.com/package/pg-int8/v/1.0.1) |
| pg-pool | 3.14.0 | MIT | [source](https://www.npmjs.com/package/pg-pool/v/3.14.0) |
| pg-protocol | 1.16.1 | MIT | [source](https://www.npmjs.com/package/pg-protocol/v/1.16.1) |
| pg-types | 2.2.0 | MIT | [source](https://www.npmjs.com/package/pg-types/v/2.2.0) |
| pgpass | 1.0.5 | MIT | [source](https://www.npmjs.com/package/pgpass/v/1.0.5) |
| postgres-array | 2.0.0 | MIT | [source](https://www.npmjs.com/package/postgres-array/v/2.0.0) |
| postgres-bytea | 1.0.1 | MIT | [source](https://www.npmjs.com/package/postgres-bytea/v/1.0.1) |
| postgres-date | 1.0.7 | MIT | [source](https://www.npmjs.com/package/postgres-date/v/1.0.7) |
| postgres-interval | 1.2.0 | MIT | [source](https://www.npmjs.com/package/postgres-interval/v/1.2.0) |
| split2 | 4.2.0 | ISC | [source](https://www.npmjs.com/package/split2/v/4.2.0) |
| xtend | 4.0.2 | MIT | [source](https://www.npmjs.com/package/xtend/v/4.0.2) |
