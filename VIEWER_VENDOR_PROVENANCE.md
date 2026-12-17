# Exported viewer dependency provenance

This record establishes verifiable provenance, cryptographic hashes, upstream corroboration, and OSV security advisory review for all **15** vendored files under `viewer_assets/vendor/` for [issue #33](https://github.com/Dicklesworthstone/beads_viewer_rust/issues/33).

All upstream origins, tarball digests, OpenType font tables, and OSV queries below were verified on **2026-12-17**. Every asset in `viewer_assets/vendor/` is embedded offline by `src/viewer_assets.rs` and checked by unit tests that recompute each file's byte length and SHA-256 digest against the canonical inventory table in this document.

## Canonical vendor inventory

| Repository path | Bytes | SHA-256 | Git blob | Upstream & version | License | Verification & origin |
| --- | ---: | --- | --- | --- | --- | --- |
| `viewer_assets/vendor/alpine-collapse.min.js` | 1,448 | `c7661d4e2cf0465e3cd693190debb5f592ac72dcc4cfe650581273767558b27b` | `a8653437ad6215bbda1e6da8d6f4bde8913f4425` | `@alpinejs/collapse` `3.14.3` | MIT | Exact match to npm `package/dist/cdn.min.js` ([tarball](https://registry.npmjs.org/@alpinejs/collapse/-/collapse-3.14.3.tgz)) |
| `viewer_assets/vendor/alpine.min.js` | 44,795 | `689f513978d11d69f4d33794f7296c9a586a2e55de79bb447cddbc3f474f9f07` | `b050ef14ace4f251637a30a44512e0925ea85ddd` | `alpinejs` `3.14.3` | MIT | Exact match to npm `package/dist/cdn.min.js` ([tarball](https://registry.npmjs.org/alpinejs/-/alpinejs-3.14.3.tgz)) |
| `viewer_assets/vendor/bv_graph.js` | 37,146 | `d746d85abc80463e8f227f3ecbefb17d741e6c1a69d293630deefcb0513b1503` | `7a84907c05bb8c34c713627a85f5454ddf7cbe84` | `bv-graph-wasm` `0.1.0` (`wasm-bindgen` `0.2.106`) | MIT | Prebuilt JS glue imported verbatim from `Dicklesworthstone/beads_viewer` commit `3a4e892570e830f0b47fda089bc5601de34d20d3` (`bv-graph-wasm` source not carried in this repo) |
| `viewer_assets/vendor/bv_graph_bg.wasm` | 217,736 | `fb2c84eeab8711efbf282b1c0db33c968cf829c14ceccca1ead9ad765e2e0449` | `53a8b25194cf82340623b002ed28f1d11881568a` | `bv-graph-wasm` `0.1.0` (`rustc 1.93.0-nightly b84478a1c`) | MIT | Prebuilt WASM binary imported verbatim from `Dicklesworthstone/beads_viewer` commit `3a4e892570e830f0b47fda089bc5601de34d20d3` (`bv-graph-wasm` source not carried in this repo) |
| `viewer_assets/vendor/chart.umd.min.js` | 205,399 | `d2af8974e95271638772e9e9524db5b9a6f58d6ec2d5d781400447b4a31c681e` | `78c4e5d02685ec7135d573e260be15e6fbbbe26e` | `chart.js` `4.4.1` | MIT | Exact match to [jsDelivr `chart.umd.min.js`](https://cdn.jsdelivr.net/npm/chart.js@4.4.1/dist/chart.umd.min.js); body after 274-byte jsDelivr comment matches npm `package/dist/chart.umd.js` ([tarball](https://registry.npmjs.org/chart.js/-/chart.js-4.4.1.tgz)) |
| `viewer_assets/vendor/d3.v7.min.js` | 279,706 | `f2094bbf6141b359722c4fe454eb6c4b0f0e42cc10cc7af921fc158fceb86539` | `33bb880268a5403d6aa21a12389470cebd66e512` | `d3` `7.9.0` | ISC | Exact match to npm `package/dist/d3.min.js` ([tarball](https://registry.npmjs.org/d3/-/d3-7.9.0.tgz)) |
| `viewer_assets/vendor/dompurify.min.js` | 31,296 | `a13be6d8a4a810f42894a3112b219d642e403146100afee22d923a0ae9476d64` | `b08f4e5cea432aecb2ce59d5eb895d4e697b491a` | `dompurify` `3.5.1` | MPL-2.0 OR Apache-2.0 | Exact match to signed GitHub tag `3.5.1` (`64db5871...`) and npm `package/dist/purify.min.js` ([tarball](https://registry.npmjs.org/dompurify/-/dompurify-3.5.1.tgz)) |
| `viewer_assets/vendor/force-graph.min.js` | 161,737 | `af9324ce63bb87f330643c04a9062ca17b3be32826234012197ced595eb0f83a` | `da0f283f5911b9f34dac4f3d4e6e2655ee3e6dbe` | `force-graph` `1.43.5` | MIT | Exact match to npm `package/dist/force-graph.min.js` ([tarball](https://registry.npmjs.org/force-graph/-/force-graph-1.43.5.tgz)) |
| `viewer_assets/vendor/inter-variable.woff2` | 23,812 | `4bfb027b313b0487d4e2f1c3d2781d4011f8155b46744ad5799077dc103e8f0b` | `d941d16f419b80f5cdb3a3b4db33b9c1f63a896f` | Inter `4.001;git-66647c0bb` (Google Fonts v18 Latin Regular subset; static, no `fvar` table) | OFL-1.1 | Exact match to [Google Fonts v18 Inter 400 Latin WOFF2](https://fonts.gstatic.com/s/inter/v18/UcCO3FwrK3iLTeHuS_nVMrMxCp50SjIw2boKoduKmMEVuLyfAZ9hiJ-Ek-_EeA.woff2) |
| `viewer_assets/vendor/jetbrains-mono-regular.woff2` | 92,380 | `f1a7a03672cdd494ce0d5543fac6e4360fe22403c6de297fdc2e55a815f7baff` | `66c54672c787c0756adf28d5823b4944009a8701` | JetBrains Mono `2.305` (`ttfautohint v1.8.4.7-5d5b`) | OFL-1.1 | Exact match to [`JetBrains/JetBrainsMono@02bb50b0`](https://raw.githubusercontent.com/JetBrains/JetBrainsMono/02bb50b082dad9ef8a0f33ac393839202b760223/fonts/webfonts/JetBrainsMono-Regular.woff2) |
| `viewer_assets/vendor/marked.min.js` | 36,546 | `0a0fbf5ea62f007e7ede02d6f75b4eb142ee8acb310cd957ed566af3304c0bcc` | `f7ba710c37fe7b78342754279a99283498d2a1f6` | `marked` `14.1.4` | MIT | Exact match to npm `package/marked.min.js` ([tarball](https://registry.npmjs.org/marked/-/marked-14.1.4.tgz)) |
| `viewer_assets/vendor/mermaid.min.js` | 5,757,583 | `9b5293fd4b93ee841010d1089147c585d2a29a7f9605070d2a0d8d3c32f90820` | `5a99da81d06e83448daf7c6d48ca6d48836318e3` | `mermaid` `12.4.1` (bundles `DOMPurify 3.4.17`) | MIT (bundled DOMPurify: MPL-2.0 OR Apache-2.0) | Exact match to npm `package/dist/mermaid.min.js` ([tarball](https://registry.npmjs.org/mermaid/-/mermaid-12.4.1.tgz)) |
| `viewer_assets/vendor/sql-wasm.js` | 49,857 | `558a72c3ab3415d0e6d243cfd23f9d61543600d59054b4b7b8da3cd65f6b9fd4` | `f4e407ef8cae30fdde1b4776f4e0d565ecf8df19` | `sql.js` `1.10.3` | MIT | Exact match to npm `package/dist/sql-wasm.js` ([tarball](https://registry.npmjs.org/sql.js/-/sql.js-1.10.3.tgz)) |
| `viewer_assets/vendor/sql-wasm.wasm` | 655,300 | `d7e61b828523001f26ce0b3f88dabcf6c12e5e6edf80eb4f08b26ac7b946ff88` | `88a5a223783b687c4ff9eb730a9c6fc77aa8fcf2` | `sql.js` `1.10.3` (SQLite `3.45.2`) | MIT (`sql.js`); public domain (SQLite) | Exact match to npm `package/dist/sql-wasm.wasm` ([tarball](https://registry.npmjs.org/sql.js/-/sql.js-1.10.3.tgz)) |
| `viewer_assets/vendor/tailwindcss.js` | 407,279 | `176e894661aa9cdc9a5cba6c720044cbbf7b8bd80d1c9a142a7c24b1b6c50d15` | `573c16591e4f7cd6589021809c73a71606439a4e` | Tailwind CSS Play CDN `3.4.17` | MIT | Exact match to [Tailwind Play CDN `3.4.17`](https://cdn.tailwindcss.com/3.4.17) |

## DOMPurify 3.5.1

The official stable release was checked on **2026-12-17**. The vendored file is the exact upstream distribution file; it has not been rebuilt, reformatted, or modified. It replaces the earlier `3.4.16` update (after upstream declared `3.4.x` end-of-life with `3.5.0` and published five post-`3.4.16` configuration-dependent advisories).

| Item | Recorded value |
| --- | --- |
| Repository path | `viewer_assets/vendor/dompurify.min.js` |
| Upstream project | [cure53/DOMPurify](https://github.com/cure53/DOMPurify) |
| Release | [3.5.1](https://github.com/cure53/DOMPurify/releases/tag/3.5.1), published 2026-12-02T11:04:16Z; neither draft nor prerelease |
| Annotated tag object | `b1352d9e4a0a7bb112e12849afd067a3f32983bd` |
| Tag target commit | `64db587148c15e3c7be227f360e0c6d2f139e536` |
| Exact file origin | [dist/purify.min.js at the pinned commit](https://raw.githubusercontent.com/cure53/DOMPurify/64db587148c15e3c7be227f360e0c6d2f139e536/dist/purify.min.js) |
| File bytes | 31,296 |
| File SHA-256 | `a13be6d8a4a810f42894a3112b219d642e403146100afee22d923a0ae9476d64` |
| Git blob object | `b08f4e5cea432aecb2ce59d5eb895d4e697b491a` |
| License | MPL-2.0 OR Apache-2.0; preserve the upstream license header and [license terms](https://github.com/cure53/DOMPurify/blob/64db587148c15e3c7be227f360e0c6d2f139e536/LICENSE) |

GitHub reports the annotated tag's signature as verified with reason `valid` in the [tag object API](https://api.github.com/repos/cure53/DOMPurify/git/tags/b1352d9e4a0a7bb112e12849afd067a3f32983bd). This is GitHub's verification result, not a claim of separate local GPG verification.

### Published package corroboration (DOMPurify 3.5.1)

The [npm version metadata](https://registry.npmjs.org/dompurify/3.5.1) identifies the same Git commit (`64db587148c15e3c7be227f360e0c6d2f139e536`). The published tarball was read and hashed without installing a package or introducing a package-manager project.

| Item | Recorded value |
| --- | --- |
| Tarball | [dompurify-3.5.1.tgz](https://registry.npmjs.org/dompurify/-/dompurify-3.5.1.tgz) |
| Tarball bytes | 341,709 |
| Tarball SHA-1 | `554f0ec067e61a0952c4d922e4a89b0809331558`, matching the registry shasum |
| Tarball SHA-256 | `a13c474a366d6541480de303d81602ee7c5c2f1f4f343e8ccb0cc004a4e9e7ca` |
| Registry integrity | `sha512-9fRTM0QJhaSDzR2y4Ym59AW3J3wvNIsQrFQmDilCsExEA/Daks2t5UXh75tE38PB7v8S2/3+JP1UT89Zo9YvEg==`, matching the downloaded tarball |
| Package member | `package/dist/purify.min.js` |
| Member identity | 31,296 bytes; SHA-256 `a13be6d8a4a810f42894a3112b219d642e403146100afee22d923a0ae9476d64`; identical to the pinned upstream file |

Historical progression in this repository:
- Initial import (`28d1efe`): DOMPurify `3.0.6`, 20,931 bytes, SHA-256 `ea4b09082ca4ba0ae71be6431a097678751d0453b9c52a4d2c7c39a2166ed9fc`.
- Intermediate update (`522ccbe`): DOMPurify `3.4.16`, 28,885 bytes, SHA-256 `2c90a9b46d6463f26038a29b686e82bc91de01fdac9d5229e7cfe3b360134ea2` (signed tag `7858197e2a666b21fd482773fd0157fff059a537`, commit `b9b9d80f7e401771c2ccaef5f45def7eec8f27d7`).
- Current release: DOMPurify `3.5.1`, 31,296 bytes (+2,411 bytes vs `3.4.16`; +10,365 bytes vs `3.0.6`). Size differences are not latency or memory measurements.

## Mermaid 12.4.1 (and embedded DOMPurify 3.4.17)

The official stable `12.x` release was checked on **2026-12-17**. The vendored file is the exact upstream npm distribution bundle `package/dist/mermaid.min.js`; it has not been rebuilt, reformatted, or modified. It replaces the previous `10.9.3` bundle (3,336,760 bytes, SHA-256 `5a8ec91820bd55afef049068489369910e5d6ce70c8103952f27e29d3e76e8bc`, verified byte-identical to `mermaid@10.9.3`'s `package/dist/mermaid.min.js`), which carried 8 Mermaid OSV advisories and embedded vulnerable `DOMPurify 3.1.6` (25 OSV advisories).

| Item | Recorded value |
| --- | --- |
| Repository path | `viewer_assets/vendor/mermaid.min.js` |
| Upstream project | [mermaid-js/mermaid](https://github.com/mermaid-js/mermaid) |
| Release | [mermaid@12.4.1](https://github.com/mermaid-js/mermaid/releases/tag/mermaid%4012.4.1), published 2026-12-01T15:41:26Z; neither draft nor prerelease |
| Annotated tag object | `e010c37358fd1df74777fd093e60168ec98a1c2e` (unsigned tag on GitHub) |
| Tag target commit | `9667c1be1b0735890aa3d2663b4bc3a9cd5be613` |
| Tarball | [mermaid-12.4.1.tgz](https://registry.npmjs.org/mermaid/-/mermaid-12.4.1.tgz) |
| Tarball bytes | 28,061,266 |
| Tarball SHA-1 | `989d060cb9715fed849a74ad550911519300fcc5`, matching the registry shasum |
| Tarball SHA-256 | `451500a73f3f24f6c973ba489dd12cdefa393511d14c3425037b5ba022a34dd6` |
| Registry integrity | `sha512-8uCLCSeow+N6CrNzAB54lbNFipC1DOPXZeOTeSlfvJaNUohg0A9eebmJNxs4Ik/OyEDqmF2thvyCzkwkmNnTtg==`, matching the downloaded tarball |
| Package member | `package/dist/mermaid.min.js` |
| Member identity | 5,757,583 bytes; SHA-256 `9b5293fd4b93ee841010d1089147c585d2a29a7f9605070d2a0d8d3c32f90820`; Git blob `5a99da81d06e83448daf7c6d48ca6d48836318e3` |
| Embedded sanitizer | `DOMPurify 3.4.17` (`@license DOMPurify 3.4.17`, matching `mermaid@12.4.1` dependency `"dompurify": "^3.4.17"`) |
| License | MIT (bundled DOMPurify: MPL-2.0 OR Apache-2.0) |

**Why `12.4.1` rather than `13.0.0`:** `mermaid@13.0.0` (published 2026-12-16T20:56:16Z, commit `4a8460282dc6802e8c818d04d4be116b79d7d48a`) was inspected during this audit. It is a major architectural rewrite (`@mermaid-js/core`, "DOM-free Mermaid core") that removes `mermaid.mermaidAPI` and removes DOMPurify entirely (`dompurifyConfig: "removed"`). Staying on the current stable `12.4.1` release resolves all Mermaid OSV advisories, upgrades Mermaid's bundled DOMPurify from `3.1.6` to `3.4.17`, preserves `securityLevel: 'strict'` and `mermaid.mermaidAPI`, and remains drop-in compatible with `viewer_assets/index.html` and `viewer_assets/viewer.js`. The bundle adds 2,420,823 bytes relative to `10.9.3`; this size difference is not a latency or memory measurement.

## Remaining vendored library and asset provenance

### Published npm packages (verified against registry tarballs)

| Asset | Package & version | GitHub tag / commit | Tarball SHA-1 (matches registry) | Tarball SHA-256 | Registry integrity (`sha512`) | Package member & comparison |
| --- | --- | --- | --- | --- | --- | --- |
| `alpine.min.js` | `alpinejs@3.14.3` | `alpinejs/alpine` `v3.14.3` (`554101dfdaaa91b9c3ab01d6380194b0b6e3081e`) | `86aba185304d42f310b010c612d8bca8dc4f2d78` | `6122dfca2ad707d55305cbd796a6b4bf3082ec8735857650657f23614f90c9a1` | `sha512-cL8JBEDAm4UeVjTN5QnFl8QgMGUwxFn1GvQvu3RtfAHUrAPRahGihrsWpKnEK9L0QMqsAPk/R8MylMWKHaK33A==` | `package/dist/cdn.min.js` (exact byte match) |
| `alpine-collapse.min.js` | `@alpinejs/collapse@3.14.3` | `alpinejs/alpine` `v3.14.3` (`554101dfdaaa91b9c3ab01d6380194b0b6e3081e`) | `f098acc1bbe5fdb6a247281b0c4f544ef24a6fc9` | `877c1217d8cbc7cf1cd0f3988e4c464aeeccb4e279ffce52e57f5a25f3ea839e` | `sha512-gqyzDLf6i6GPzqJROClVXpq10q/5gYfmcnmBs+UGHkHHeu7VYkMJUzH/ukPmbRmnJnZ2xkjEZz6yRrjun6N88A==` | `package/dist/cdn.min.js` (exact byte match) |
| `chart.umd.min.js` | `chart.js@4.4.1` | `chartjs/Chart.js` `v4.4.1` (`ac53fd282ee1a35512b219c9e31a0a64a8356cea`) | `ac5dc0e69a7758909158a96fe80ce43b3bb96a9f` | `9ee0a0470ab0888f95f2cd380b219c9e31a0a64a8356cea970f49bbfa829fd83` | `sha512-C74QN1bxwV1v2PEujhmKjOZ7iUM4w6BWs23Md/6aOZZSlwMzeCIDGuZay++rBgChYru7/+QFeoQW0fQoP534Dg==` | Exact match to [jsDelivr `chart.umd.min.js`](https://cdn.jsdelivr.net/npm/chart.js@4.4.1/dist/chart.umd.min.js); strips 274-byte jsDelivr "Skipped minification" comment to match `package/dist/chart.umd.js` (205,125 bytes, SHA-256 `74401d738dd3e03ee5dfb3b6841210fe2c4ead8a960c4011ca4ba0b78a9fd8f3`) verbatim |
| `d3.v7.min.js` | `d3@7.9.0` | `d3/d3` `v7.9.0` (`1f8dd3b92960f58726006532c11e9457864513ec`) | `579e7acb3d749caf8860bd1741ae8d371070cd5d` | `7e36605710a2ba54846797c8c6d888911341b215ae53257dc32a49a0b824355e` | `sha512-e1U46jVP+w7Iut8Jt8ri1YsPOvFpg46k+K8TpCb0P+zjCkjkPnV7WzfDJzMHy1LnA+wj5pLT1wjO901gLXeEhA==` | `package/dist/d3.min.js` (exact byte match) |
| `force-graph.min.js` | `force-graph@1.43.5` | `vasturiano/force-graph` `v1.43.5` (`34648d0464c84b1f22195513cb09fa9b3e6c5c4f`) | `f1b1c1c014a01d435c48b8618d4d54c194fcbd8f` | `5fda26aa2afd391ba8c74ec8b3a2a811cfc40650156bc0227b9f000f6260b262` | `sha512-HveLELh9yhZXO/QOfaFS38vlwJZ/3sKu+jarfXzRmbmihSOH/BbRWnUvmg8wLFiYy6h4HlH4lkRfZRccHYmXgA==` | `package/dist/force-graph.min.js` (exact byte match) |
| `marked.min.js` | `marked@14.1.4` | `markedjs/marked` `v14.1.4` (`10a53d9547c3cad58d9b217356fbaacaf60a3d09`) | `5e348de817bfa35a11e71de7e41dd7c3fdb186a9` | `fdd5f88e39297768b0a18b2b94a5da9abfd2abe4407bcfb44d1fc5d81d587c86` | `sha512-vkVZ8ONmUdPnjCKc5uTRvmkRbx4EAi2OkTOXmfTDhZz3OFqMNBM1oTTWwTr4HY4uAEojhzPf+Fy8F1DWa3Sndg==` | `package/marked.min.js` (exact byte match) |
| `sql-wasm.js`, `sql-wasm.wasm` | `sql.js@1.10.3` | `sql-js/sql.js` `v1.10.3` (`d58d741189660f64555a603fbebfe4fae6a121bd`) | `cd05043a9e2667010cd0520180577c90df8dd990` | `ca1d58734183c5bbe14d2a7eee4637c40f2be1ae765609b0d589123a8070bb25` | `sha512-H46aWtQkdyjZwFQgraUruy5h/DyJBbAK3EA/WEMqiqF6PGPfKBSKBj/er3dVyYqVIoYfRf5TFM/loEjtQIrqJg==` | `package/dist/sql-wasm.js` and `package/dist/sql-wasm.wasm` (both exact byte matches; runtime `SELECT sqlite_version()` returns `3.45.2`) |

### Play CDN, font, and prebuilt WASM assets

- **`viewer_assets/vendor/tailwindcss.js`** (407,279 bytes, SHA-256 `176e894661aa9cdc9a5cba6c720044cbbf7b8bd80d1c9a142a7c24b1b6c50d15`): Verified byte-identical to `https://cdn.tailwindcss.com/3.4.17` (Tailwind CSS Play CDN browser JIT bundle for [tailwindlabs/tailwindcss `v3.4.17`](https://github.com/tailwindlabs/tailwindcss/releases/tag/v3.4.17), commit `4f9f603e12b51cc53b8a09c7739b8f88c8eb87eb`, MIT license). This is a browser-hosted Play CDN build rather than a member of the `tailwindcss` npm tarball.
- **`viewer_assets/vendor/inter-variable.woff2`** (23,812 bytes, SHA-256 `4bfb027b313b0487d4e2f1c3d2781d4011f8155b46744ad5799077dc103e8f0b`): Verified byte-identical to Google Fonts v18 `https://fonts.gstatic.com/s/inter/v18/UcCO3FwrK3iLTeHuS_nVMrMxCp50SjIw2boKoduKmMEVuLyfAZ9hiJ-Ek-_EeA.woff2`. Decompressing the WOFF2 Brotli payload and reading its OpenType `name` table identifies `Inter Regular`, `Version 4.001;git-66647c0bb`, `Copyright 2016 The Inter Project Authors (https://github.com/rsms/inter)`, SIL OFL 1.1 (`https://openfontlicense.org`). **Honest provenance note:** despite the legacy filename `inter-variable.woff2` and `@font-face` weight range in `styles.css`, the file contains no `fvar` table and is a static Regular Latin subset.
- **`viewer_assets/vendor/jetbrains-mono-regular.woff2`** (92,380 bytes, SHA-256 `f1a7a03672cdd494ce0d5543fac6e4360fe22403c6de297fdc2e55a815f7baff`): Verified byte-identical to `fonts/webfonts/JetBrainsMono-Regular.woff2` at [JetBrains/JetBrainsMono commit `02bb50b082dad9ef8a0f33ac393839202b760223`](https://raw.githubusercontent.com/JetBrains/JetBrainsMono/02bb50b082dad9ef8a0f33ac393839202b760223/fonts/webfonts/JetBrainsMono-Regular.woff2). Its OpenType `name` table identifies `JetBrains Mono Regular`, `Version 2.305; ttfautohint (v1.8.4.7-5d5b)`, `Copyright 2020 The JetBrains Mono Project Authors`, SIL OFL 1.1.
- **`viewer_assets/vendor/bv_graph.js`** (37,146 bytes, SHA-256 `d746d85abc80463e8f227f3ecbefb17d741e6c1a69d293630deefcb0513b1503`, Git blob `7a84907c05bb8c34c713627a85f5454ddf7cbe84`) and **`viewer_assets/vendor/bv_graph_bg.wasm`** (217,736 bytes, SHA-256 `fb2c84eeab8711efbf282b1c0db33c968cf829c14ceccca1ead9ad765e2e0449`, Git blob `53a8b25194cf82340623b002ed28f1d11881568a`): Prebuilt `bv-graph-wasm` `0.1.0` WASM graph engine artifacts imported verbatim from [Dicklesworthstone/beads_viewer commit `3a4e892570e830f0b47fda089bc5601de34d20d3`](https://github.com/Dicklesworthstone/beads_viewer/tree/3a4e892570e830f0b47fda089bc5601de34d20d3/bv-graph-wasm) (2025-12-16). Embedded strings in `bv_graph_bg.wasm` record compilation with `rustc 1.93.0-nightly (b84478a1c 2025-11-30)`, `wasm-bindgen 0.2.106`, `serde-wasm-bindgen 0.6.5`, and `js-sys 0.3.83`. **Honest provenance note:** `beads_viewer_rust` does not vendor the `bv-graph-wasm` Rust source crate or its build pipeline locally, so these two binaries are pinned by exact SHA-256 and upstream Go-repository commit rather than rebuilt from local source here.

## OSV advisory audit summary

All npm-published vendored packages were queried read-only against the OSV batch API (`https://api.osv.dev/v1/querybatch`) on **2026-12-17**:

| Asset / package | Version checked | OSV records | Reachability & remediation notes |
| --- | --- | ---: | --- |
| `alpinejs` (`alpine.min.js`) | `3.14.3` | 0 | Clean in OSV. |
| `@alpinejs/collapse` (`alpine-collapse.min.js`) | `3.14.3` | 0 | Clean in OSV. |
| `chart.js` (`chart.umd.min.js`) | `4.4.1` | 0 | Clean in OSV. |
| `d3` (`d3.v7.min.js`) | `7.9.0` | 0 | Clean in OSV. |
| `dompurify` (`dompurify.min.js`) | `3.5.1` (was `3.4.16` / `3.0.6`) | 0 | Clean in OSV. Replaces `3.4.16` (5 post-`3.4.16` configuration-dependent OSV hits: `GHSA-c6gr-qvv4-5v3f`, `GHSA-cg2g-xh64-v4q7`, `GHSA-mrv2-3pqr-j5jr`, `GHSA-qm7q-q8h9-jg8q`, `GHSA-hrxw-jjj6-2g2j`) and original `3.0.6` (25 hits). |
| `force-graph` (`force-graph.min.js`) | `1.43.5` | 0 | Clean in OSV. |
| `marked` (`marked.min.js`) | `14.1.4` | 0 | Clean in OSV. |
| `mermaid` (`mermaid.min.js`) | `12.4.1` (was `10.9.3`) | 0 | Clean in OSV for `mermaid@12.4.1`. Replaces `10.9.3` (8 Mermaid OSV hits: `GHSA-2v8p-3f2j-5mp7`, `GHSA-6m6c-36f7-fhxh`, `GHSA-6x64-9x62-f2gx`, `GHSA-7rqq-prvp-x9jh`, `GHSA-87f9-hvmw-gh4p`, `GHSA-c4c3-pg64-4m4v`, `GHSA-ghcm-xqfw-q4vr`, `GHSA-xcj9-5m2h-648r`). See embedded DOMPurify note below. |
| `mermaid` embedded `dompurify` | `3.4.17` (was `3.1.6`) | 2 (non-reachable) | Replaces embedded `DOMPurify 3.1.6` (25 hits). The 2 remaining OSV records for `3.4.17` (`GHSA-qm7q-q8h9-jg8q` / `CVE-2026-140391` and `GHSA-hrxw-jjj6-2g2j` / `CVE-2026-144292`) both require `SAFE_FOR_TEMPLATES: true`. Direct inspection of all 8 `.sanitize(` calls in `mermaid@12.4.1` and `getMermaidConfig()` in `viewer_assets/index.html` verifies that neither Mermaid nor the viewer enables `SAFE_FOR_TEMPLATES`, `PARSER_MEDIA_TYPE: 'application/xhtml+xml'`, `IN_PLACE`, or custom `dompurifyConfig`. |
| `sql.js` (`sql-wasm.js`, `sql-wasm.wasm`) | `1.10.3` (SQLite `3.45.2`) | 0 (npm) | Clean in OSV for npm `sql.js@1.10.3`. **Scope note:** npm OSV queries do not track embedded C SQLite CVEs separately; `beads.sqlite3` loaded by `viewer.js` is produced by `bvr --export-pages` and verified against its SHA-256 manifest before opening. |
| `tailwindcss` (`tailwindcss.js`) | `3.4.17` | 0 | Clean in OSV for `tailwindcss@3.4.17`. |
| `inter-variable.woff2`, `jetbrains-mono-regular.woff2` | Inter `4.001`, JetBrains Mono `2.305` | N/A | Static WOFF2 font files; no npm package advisory stream. |
| `bv_graph.js`, `bv_graph_bg.wasm` | `bv-graph-wasm` `0.1.0` | N/A | Prebuilt Rust/WASM module from `Dicklesworthstone/beads_viewer@3a4e8925`; operates on exported issue/edge IDs inside browser WASM sandbox. |

## Rendering context and advisory scope

### Markdown and description surfaces (`dompurify.min.js`)

The shared helpers in `viewer_assets/viewer.js` call `DOMPurify.sanitize(marked.parse(source))` or `DOMPurify.sanitize(marked.parseInline(source))` with default sanitizer options. Missing, unsupported, incomplete, or throwing libraries cause the original source to be escaped as literal text. The issue and graph detail panels assign the sanitized string to ordinary `div` elements through Alpine `x-html`; the issue-list excerpt uses a `p` element.

The inspected helper does not enable `SAFE_FOR_TEMPLATES`, `IN_PLACE`, `RETURN_DOM`, `PARSER_MEDIA_TYPE: 'application/xhtml+xml'`, custom allowlists, hooks, or cross-realm DOM inputs. It does not intentionally wrap sanitized output in raw-text elements. Version-range correlation alone does not establish that a configuration-dependent advisory is exploitable in these paths.

| Upstream advisory | Relevance to the viewer |
| --- | --- |
| [GHSA-gx9m-whjm-85jf / CVE-2024-47875](https://github.com/cure53/DOMPurify/security/advisories/GHSA-gx9m-whjm-85jf) | Nesting-based mutation XSS affected the original `3.0.6` range. Default string sanitization followed by HTML insertion is covered by browser regression tests. |
| [GHSA-mmhx-hmjr-r674 / CVE-2024-45801](https://github.com/cure53/DOMPurify/security/advisories/GHSA-mmhx-hmjr-r674) | Special nesting can bypass depth checks, and prototype pollution can also undermine them. Covered by chained-template regression cases. |
| [GHSA-vhxf-7vqr-mrjg / CVE-2025-26791](https://github.com/advisories/GHSA-vhxf-7vqr-mrjg) | Requires `SAFE_FOR_TEMPLATES: true`, which is absent from the viewer helpers and Mermaid. |
| [GHSA-h8r8-wccr-v5f2 / CVE-2026-3126](https://github.com/cure53/DOMPurify/security/advisories/GHSA-h8r8-wccr-v5f2) | Requires raw-text recontextualization, not present in the ordinary detail-panel `div` sinks; raw-text tag payloads remain in the default regression corpus. |
| [GHSA-87xg-pxx2-7hvx / CVE-2026-47423](https://github.com/cure53/DOMPurify/security/advisories/GHSA-87xg-pxx2-7hvx) | Bounded `selectedcontent` fixture pins the current default content-removal contract (reported affected release was `3.4.4`, not `3.0.6`). |
| `GHSA-c6gr-qvv4-5v3f`, `GHSA-cg2g-xh64-v4q7`, `GHSA-mrv2-3pqr-j5jr`, `GHSA-qm7q-q8h9-jg8q`, `GHSA-hrxw-jjj6-2g2j` | Post-`3.4.16` advisories requiring `PARSER_MEDIA_TYPE: 'application/xhtml+xml'`, `SAFE_FOR_TEMPLATES: true`, or `IN_PLACE: true` + hooks. None of those prerequisites exist in `viewer.js`, and upgrading standalone `dompurify.min.js` to `3.5.1` eliminates all five version-level hits. |

### Dependency diagram surface (`mermaid.min.js`)

`viewer_assets/index.html` initializes Mermaid with `startOnLoad: false` and `securityLevel: 'strict'`, and does not pass `dompurifyConfig` or `SAFE_FOR_TEMPLATES`. `viewer_assets/viewer.js` builds `flowchart TB` definitions using generated opaque node identifiers (`n0`, `n1`, ...) rather than interpolating raw issue IDs into Mermaid identifiers or `click` callback code, escapes label punctuation with Mermaid `#codepoint;` entities, and binds click/keyboard navigation exclusively through DOM APIs (`addEventListener`) after `mermaid.render(...)` returns SVG.

Even with those application-level defenses, Mermaid `10.9.3` carried an outdated embedded `DOMPurify 3.1.6` and eight Mermaid-specific advisories (`CVE-2025-54881`, `CVE-2026-41148`, `CVE-2026-41149`, `CVE-2026-41150`, `CVE-2026-41159`, `CVE-2026-50159`, `CVE-2026-71436`, `CVE-2026-71438`). Upgrading to `mermaid@12.4.1` eliminates all eight Mermaid advisories and brings Mermaid's embedded sanitizer to `DOMPurify 3.4.17`.

## Browser regression corpus

### Standalone DOMPurify mutation corpus

The corpus in `scripts/test_viewer_search.cjs` pins 18 upstream default-sanitize cases from `cure53/DOMPurify` (`test/fixtures/expect.mjs` and `test/test-suite.js`):
- Five nesting-based mXSS cases, attribute-based cases 2/3 and 3/3, both removal-based cases (`xmp`, `noembed`), and both fake-element namespace-confusion cases (`svg`, `math`).
- Declarative template image insertion, a marker inside MathML, chained templates with 96 nested `b` elements per link (4, 6, and 8 links), the default declarative-shadow-template case, and the bounded outside-select `selectedcontent` content-drop case.

The scenario `security: exported DOMPurify neutralizes upstream mutation cases offline` exports a real `--export-pages` dashboard, verifies emitted assets byte-for-byte against the checkout, checks direct default `DOMPurify.sanitize` + live-div insertion, and then checks the exported excerpt, issue modal, and graph detail panel.

### Mermaid diagram security and mutation scenarios

`scripts/test_viewer_search.cjs` tests the Mermaid diagram rendering path with:
- Five dependency-diagram navigation and escaping scenarios (`reopens after ordinary issue navigation`, `preserves distinct issue IDs`, `preserves comma-containing dependency IDs`, `renders quoted issue IDs literally`, `renders HTML-like issue IDs literally`).
- `security: exported Mermaid diagram neutralizes XSS and mutation payloads offline`:
  1. Exports a real `--export-pages` bundle containing issues whose IDs and titles carry nesting mXSS, SVG/foreignObject attribute mutation, Mermaid syntax-breakout + `click`/`style` callback injection, `%%{init:{"securityLevel":"loose"}}%%` directive injection, Alpine directive attributes, and `<script>`/`<svg onload>` payloads. Opens each in the real issue modal, renders the dependency diagram, toggles dark/light theme to re-render, and verifies exact literal labels, `securityLevel === 'strict'`, inert DOM (walking `foreignObject`, `template`, and open shadow roots), zero dialogs, zero `window.__viewerPayloads`, and zero external requests.
  2. Directly invokes the viewer's initialized `window.mermaid.render(...)` on raw unescaped Mermaid diagrams (raw HTML/mXSS flowchart labels, raw `click ... javascript:` callbacks, `%%{init:{"securityLevel":"loose"}}%%` downgrade attempts, sequence diagram label XSS, state diagram `classDef` HTML injection, and CSS `classDef` injection) and inspects each rendered SVG in a live DOM probe container so defense-in-depth inside Mermaid's embedded `DOMPurify 3.4.17` is exercised independently of `viewer.js`'s `#codepoint;` escaping.

## Reproduction and validation status

Use an existing supported Playwright/Chromium runtime (no repository npm manifest or additional dependency is required):

```sh
cargo build --locked
NODE_PATH=/path/to/node_modules \
BVR_CHROMIUM_EXECUTABLE=/path/to/chrome-headless-shell \
BVR_BIN="$PWD/target/debug/bvr" \
BVR_VIEWER_ARTIFACT_DIR="$PWD/target/bvr-viewer-artifacts" \
node --test --test-name-pattern='security:' scripts/test_viewer_search.cjs
```

For library-only comparisons against earlier vendored assets (without modifying exported files):
- `BVR_DOMPURIFY_REVISION=<git-rev>` serves only `vendor/dompurify.min.js` from that revision.
- `BVR_MERMAID_REVISION=<git-rev>` serves only `vendor/mermaid.min.js` from that revision.
- `BVR_VIEWER_REVISION=<git-rev>` serves `index.html`, `viewer.js`, and `graph.js` from that revision.

### Recorded validation results

- **2026-10-10 (`522ccbe`, DOMPurify `3.4.16`):** 11/11 security scenarios passed in Chromium 151.0.7922.34 / Playwright 1.62.1 / Node 24.19.0; full 48-test suite finished 47/48 with one isolated 10,002-issue bottleneck search wait timeout that passed 4/4 on bounded rerun.
- **2026-12-17 (full 15-asset provenance + DOMPurify `3.5.1` + Mermaid `12.4.1`):**
  - **Rust verification (Linux `x86_64-unknown-linux-gnu`, `rustc 1.100.0-nightly (908501772 2026-08-30)`, `--locked`):**
    - `cargo test --locked --lib viewer_assets`: **44/44 passed** (including SHA-256 and byte-count verification of all 15 `viewer_assets/vendor/*` files against the canonical table above, DOMPurify `3.5.1` / Mermaid `12.4.1` + embedded `DOMPurify 3.4.17` checks, and `index.html` `securityLevel: 'strict'` checks).
    - `cargo test --locked --test export_pages` (with `TMPDIR=/tmp`): **63/63 passed**.
    - `cargo test --locked --test e2e_export_pages` (with `TMPDIR=/tmp`): **20/20 passed**.
    - `cargo test --locked --test export_md`: **9/9 passed**.
  - **Real browser security verification (Google Chrome for Testing `159.0.8154.6`, Playwright `1.59.1`, Node `v20.19.4`):**
    - `node --test --test-name-pattern='security:|harness:' scripts/test_viewer_search.cjs`: **18/18 passed, 0 failed** (137.0s): 1 disabled-sanitizer negative control (`harness:`), 9 library-availability/fault scenarios, 1 DOMPurify `3.5.1` mutation corpus scenario (all 18 direct + 60 exported surface checks), 1 graph tooltip scenario, 5 dependency-diagram navigation/escaping scenarios, and 1 new Mermaid `12.4.1` XSS/mutation scenario (6 exported modal/theme-toggle checks + 6 direct `mermaid.render()` checks, all 12 completing with zero dialogs, zero executed payloads, and zero external requests).
    - Library-only comparison (`BVR_MERMAID_REVISION=141d8734c`, serving legacy Mermaid `10.9.3` / embedded `DOMPurify 3.1.6` with current `viewer.js` `#codepoint;` escaping and `securityLevel: 'strict'`): completed the 12 Mermaid checks with zero executed payloads in Chromium `159.0.8154.6`, confirming no live exploit was demonstrated against `10.9.3` under current application defenses; the upgrade to `12.4.1` eliminates 8 version-level Mermaid OSV advisories and replaces embedded `DOMPurify 3.1.6` (25 advisories) with `3.4.17`.
  - **Unrun / not claimed in this change:** the 66 non-security scenarios in `scripts/test_viewer_search.cjs` (`integrity:`, `desktop:`, `mobile:`, `bottlenecks:`, `standalone:`), same-host latency/memory A/A benchmark distributions against measured noise (only byte deltas are recorded above), local rebuild reproducibility of the prebuilt `bv_graph.js`/`bv_graph_bg.wasm` artifacts (whose `bv-graph-wasm` source lives in `Dicklesworthstone/beads_viewer`), and C-level SQLite CVE auditing beyond npm `sql.js@1.10.3`.
