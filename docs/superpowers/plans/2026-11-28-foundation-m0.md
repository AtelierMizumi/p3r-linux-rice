# Foundation (M0): Extract, Pack, Data Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use subagent-driven-development (recommended) or executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the install-time pipeline (pak → extract dir → asset pack with provenance manifest) and the `p3r-data` reader, with every pure-logic piece test-first.

**Architecture:** A Rust workspace holds `p3r-data` (only reader of pack, `measured/`, unknown registry, uniform layouts, preshader decoder) and `p3r-pack` (builder CLI). A small fresh .NET tool `p3r-extract` runs only at install time. Nothing in this plan renders; rendering starts in plan M1.

**Tech Stack:** Rust (cargo present), crates `serde`, `serde_json`, `sha2`, `thiserror`, dev `tempfile`; .NET 10 SDK + CUE4Parse for `tools/p3r-extract`; bash for the install script.

**Spec:** `docs/superpowers/specs/2026-11-28-p3r-desktop-design.md` (sections 4.1, 4.2, 5, 7 M0, 8, 10).

**Scope note:** The spec covers M0–M6. This is plan 1 of several. M1 (offscreen Item frame, which decides Xrd777 vs Astrea) gets its own plan after M0 lands, because its result changes later plans. Do not start M1 work here.

## Global Constraints

- Every pack value has class `asset` or `measured`; no third class (spec 5).
- Unknown values are never defaulted; they error naming the entry in `data/unknown.json` (spec 10).
- Only `p3r-data` knows the pack format (spec 4.2).
- Extraction key comes from the environment variable `P3R_AES_KEY` only; never written to repo, logs or errors. `p3r-extract` is written fresh; no code copied from the old `Extractor`.
- `p3r-extract` must refuse an output dir equal to or inside the pak dir, and `$P3R_EXTRACT_DIR`.
- No game asset, extract output, footage or pack is committed; `.gitignore` already covers `target/`, `tools/**/bin|obj/`.
- Test-first: write the test, see it fail for the stated reason, then implement. Never weaken an assertion.
- Commit steps run only when the owner has authorised commits this session; otherwise skip and report. No `sudo`, no push.
- Shell scripts use `#!/usr/bin/env bash`. Code, comments and docs in English.

## Review Focus

- Pack entry id containing `..`, an absolute path, or a symlink target outside the pack → must be rejected, not read.
- Pack file edited after build (hash mismatch) → read returns an error naming the id, never the bytes.
- Duplicate entry ids, missing `class`, or unknown `schema` in manifest → refuse to open the whole pack.
- Truncated or unknown preshader bytes → explicit error with offset; never skipped or guessed.
- Extract dir missing a file the recipe lists → builder fails listing all missing ids at once, writes no partial pack.

## File Structure

```
Cargo.toml                              workspace
crates/p3r-data/src/lib.rs              re-exports
crates/p3r-data/src/manifest.rs         Manifest, Entry, Class, validation
crates/p3r-data/src/pack.rs             Pack::open / read (hash-verified)
crates/p3r-data/src/layout.rs           uniform layout loader
crates/p3r-data/src/preshader.rs        opcode decoder
crates/p3r-data/src/measured.rs         measured/ loader
crates/p3r-data/src/unknown.rs          unknown registry
crates/p3r-pack/src/{lib,recipe,build,main}.rs
data/unknown.json  data/pack-recipe.json  data/measured/.gitkeep
tools/p3r-extract/                      .NET fresh tool + tests
scripts/install-assets.sh               user-run orchestrator
```

---

### Task 1: Workspace and manifest model

**Files:**
- Create: `Cargo.toml`, `crates/p3r-data/Cargo.toml`, `crates/p3r-data/src/lib.rs`, `crates/p3r-data/src/manifest.rs`
- Test: `crates/p3r-data/src/manifest.rs` (`#[cfg(test)]`)

**Interfaces:**
- Produces:
  - `enum Class { Asset, Measured }` (serde lowercase)
  - `struct Entry { id: String, class: Class, source: String, sha256: String, extracted_with: String }` (serde camelCase)
  - `struct Manifest { schema: u32, entries: Vec<Entry> }`; `const SCHEMA: u32 = 1`
  - `Manifest::validate(&self) -> Result<(), ManifestError>`; `Manifest::from_json(&str) -> Result<Manifest, ManifestError>` (parses and validates)
  - `enum ManifestError { UnknownSchema(u32), MissingClass(String), DuplicateId(String), UnsafeId(String), Malformed(String) }`

- [ ] **Step 1: Failing tests** in `manifest.rs`: `rejects_entry_without_class` (JSON entry lacking `class` → `MissingClass(id)`), `rejects_duplicate_ids`, `rejects_unsafe_ids` (`"../x"`, `"/abs"`, `"a/../b"`, empty), `rejects_schema_2` → `UnknownSchema(2)`, `accepts_valid_manifest` with one asset and one measured entry.
- [ ] **Step 2: Run** `cargo test -p p3r-data manifest` → FAIL (crate/types missing).
- [ ] **Step 3: Implement** workspace + types. Missing `class` must surface as `MissingClass` (deserialize `class` as `Option`, then map), not a generic serde error. An id is safe if non-empty, relative, and has no `..` component.
- [ ] **Step 4: Run** same command → PASS.
- [ ] **Step 5: Commit** `feat(data): manifest model with provenance rules`.

### Task 2: Hash-verified pack reader

**Files:**
- Create: `crates/p3r-data/src/pack.rs`; modify `lib.rs`
- Test: in `pack.rs` using `tempfile`

**Interfaces:**
- Consumes: `Manifest`, `Entry`, `ManifestError` (Task 1)
- Produces:
  - `struct Pack { root: PathBuf, manifest: Manifest }`
  - `Pack::open(dir: &Path) -> Result<Pack, PackError>` (reads `manifest.json`, validates)
  - `Pack::read(&self, id: &str) -> Result<Vec<u8>, PackError>`; `Pack::entry(&self, id: &str) -> Option<&Entry>`
  - `enum PackError { Manifest(ManifestError), NotFound(String), HashMismatch(String), EscapesRoot(String), Io(String) }`

- [ ] **Step 1: Failing tests:** `reads_file_with_matching_hash`; `hash_mismatch_returns_error_not_bytes` (edit file after writing manifest); `symlink_escaping_root_is_rejected` (symlink inside pack to a file outside); `unknown_id_is_not_found`; `invalid_manifest_refuses_open`.
- [ ] **Step 2: Run** `cargo test -p p3r-data pack` → FAIL.
- [ ] **Step 3: Implement.** Resolve the file path, canonicalize, require it to start with the canonical root, then hash with `sha2` and compare lowercase hex before returning.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(data): hash-verified pack reader`.

### Task 3: Uniform layout loader

**Files:**
- Create: `crates/p3r-data/src/layout.rs`; modify `lib.rs`
- Test: in `layout.rs`, reading the committed `data/uniform-layouts/*.json` via `env!("CARGO_MANIFEST_DIR")/../../data/uniform-layouts`

**Interfaces:**
- Produces:
  - `enum Slot { Vector { slot: u32, name: String }, Scalar { slot: u32, component: u8, name: String, computed: Option<String> } }`
  - `struct UniformLayout { source: String, vec4_count: u32, slots: Vec<Slot> }`
  - `UniformLayout::load_material(path: &Path) -> Result<UniformLayout, LayoutError>` for the two `*.material.json` files
  - `UniformLayout::load_collection(path: &Path) -> Result<UniformLayout, LayoutError>` for `MPC_CampCharaLookAdjust.json`
  - `UniformLayout::name_at(&self, slot: u32, component: Option<u8>) -> Option<&str>`
  - `enum LayoutError { Io(String), Malformed(String), UnknownSlotText(String) }`

- [ ] **Step 1: Read** the real JSON files first; the MPC file's key shape differs from the material files. Then write failing tests asserting exact spec values: `vec4_count == 13` for `MM_CH_Camp_OpMk_Astrea`; `name_at(0, None) == "SelectionColor"`; `name_at(9, Some(2))` is computed `DownwardVectorOffset_SpN * 0.5`; for `MB_CH_OlOpCamp_Astrea` `name_at(7, Some(1)) == "LineWidthFar"` (the Near/Far order trap); for the MPC file scalar `[0].x == "02_SpherePosX"` and vector `[3] == "04_RTShadowColor"`; a slot text that does not parse (e.g. `"[x]"`) → `UnknownSlotText`.
- [ ] **Step 2: Run** `cargo test -p p3r-data layout` → FAIL.
- [ ] **Step 3: Implement** parsing of slot keys of the form `[N]` and `[N].x|y|z|w`; treat values beginning `computed:` as computed. Keep unproven notes (`notVerified`, `notOpenYet`) as data on the struct only if a test needs them; do not invent fields.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(data): uniform layout loader`.

### Task 4: Preshader opcode decoder

**Files:**
- Create: `crates/p3r-data/src/preshader.rs`; modify `lib.rs`
- Test: in `preshader.rs`; plus an optional golden test reading `$XDG_STATE_HOME/agent-artifacts/p3r-desktop-fresh/extract/uniform/ues.json` that **skips with a printed reason** when absent

**Interfaces:**
- Produces:
  - `enum Op { Constant([f32; 4]), ScalarParam(u16), VectorParam(u16), Swizzle { count: u8, comps: [u8; 4] }, Binary(BinOp) }`
  - `enum BinOp { Add, Sub, Mul, Max }` with `fn confidence(self) -> Confidence`; `enum Confidence { Verified, Inferred }` (Mul, Max verified; Add, Sub inferred)
  - `decode(bytes: &[u8]) -> Result<Vec<Op>, DecodeError>` (postfix order)
  - `enum DecodeError { Truncated { offset: usize }, UnknownOpcode { offset: usize, byte: u8 } }`

- [ ] **Step 1: Failing tests:** `04 05 00` → `[VectorParam(5)]`; `04 02 00 23 03 00 01 02 FF` → `[VectorParam(2), Swizzle{count:3, comps:[0,1,2,0xFF]}]`; a scalar×constant program `03 05 00 02 <0.5,0,0,0 as LE f32> 07` → `[ScalarParam(5), Constant([0.5,0,0,0]), Binary(Mul)]`; `0B` → `Binary(Max)` with `Verified`; `05` → `Add` with `Inferred`; `03 05` → `Truncated{offset:0}`; byte `0xEE` → `UnknownOpcode{offset:0, byte:0xEE}`.
- [ ] **Step 2: Run** `cargo test -p p3r-data preshader` → FAIL.
- [ ] **Step 3: Implement** the decoder per `data/uniform-layouts/MM_CH_Camp_OpMk_Astrea.material.json` `opcodes` block (02 Constant 16 bytes LE f32; 03/04 uint16 LE index; 23 count then four component bytes; 05 Add, 06 Sub, 07 Mul, 0B Max). Any other byte is an error.
- [ ] **Step 4: Run** → PASS. Golden test: if `ues.json` exists, every preshader in it decodes without error and the 12 three-byte scalar programs carry indices `0..=11` in order; otherwise it prints `SKIPPED: <reason>`.
- [ ] **Step 5: Commit** `feat(data): preshader decoder`.

### Task 5: `measured/` loader and unknown registry

**Files:**
- Create: `crates/p3r-data/src/measured.rs`, `crates/p3r-data/src/unknown.rs`, `data/unknown.json`, `data/measured/.gitkeep`; modify `lib.rs`
- Test: in each module

**Interfaces:**
- Produces:
  - `struct Measurement { id: String, value: serde_json::Value, source_frames: String, method: String, tool_version: String }`
  - `Measured::load_dir(dir: &Path) -> Result<Measured, MeasuredError>`; `Measured::get(&self, id: &str) -> Option<&Measurement>`; every file entry missing `sourceFrames`, `method` or `toolVersion` → `MeasuredError::Unlabelled(id)`
  - `struct Unknown { id: String, question: String }`; `Unknowns::load(path: &Path) -> Result<Unknowns, UnknownError>`; `Unknowns::require_known(&self, id: &str) -> Result<(), UnknownError>` returns `UnknownError::StillUnknown { id, question }` when listed

- [ ] **Step 1: Failing tests:** `unlabelled_measurement_is_rejected`; `labelled_measurement_roundtrips`; `listed_unknown_errors_with_question`; `unlisted_id_is_ok`. Seed `data/unknown.json` with the 8 items of spec section 11 (ids such as `camp.makoto.material_tree`, `camp.mat.slot11y_12x_opcodes`, `outline.near_far`, `outline.collection_b1adecac`, `view_primitive.layout`, `preshader.other_materials`, `deployed.item_equip_config_stats_capture`, `cpp.timings_camera`).
- [ ] **Step 2: Run** `cargo test -p p3r-data measured unknown` → FAIL.
- [ ] **Step 3: Implement** both loaders.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(data): measured loader and unknown registry`.

### Task 6: `p3r-pack` builder and CLI

**Files:**
- Create: `crates/p3r-pack/Cargo.toml`, `src/{lib,recipe,build,main}.rs`, `data/pack-recipe.json`
- Test: `crates/p3r-pack/tests/build.rs`

**Interfaces:**
- Consumes: `Manifest`, `Entry`, `Class`, `Pack` (Tasks 1–2)
- Produces:
  - Recipe JSON: `{ "schema": 1, "entries": [ { "id": "...", "from": "relative path inside extract dir", "class": "asset", "source": "asset path in pak" } ] }`
  - `build_pack(extract_dir: &Path, recipe: &Path, out_dir: &Path, tool: &str) -> Result<Manifest, BuildError>`
  - `enum BuildError { MissingInputs(Vec<String>), UnsafePath(String), OutExists(PathBuf), Io(String) }`
  - CLI: `p3r-pack --extract <dir> --recipe <file> --out <dir>`

- [ ] **Step 1: Failing tests:** `builds_pack_that_pack_open_accepts` (round-trip through `Pack::open` + `read`); `missing_inputs_listed_together_and_no_partial_pack` (two missing → both ids in the error, `out_dir` does not exist afterwards); `refuses_existing_out_dir`; `rejects_recipe_path_escaping_extract_dir` (`"../x"`, symlink out); `output_is_deterministic` (two builds give identical manifest bytes).
- [ ] **Step 2: Run** `cargo test -p p3r-pack` → FAIL.
- [ ] **Step 3: Implement.** Build in a temp sibling dir, then rename to `out_dir` only on full success. Entries sorted by id; `extractedWith` is the `tool` argument. `data/pack-recipe.json` starts with the files the M1 plan will need only if the extract tree lists them; otherwise leave `entries` empty and add a note in the M1 plan. Do not guess ids.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(pack): deterministic pack builder`.

### Task 7: `p3r-extract` (.NET, install-time)

**Files:**
- Create: `tools/p3r-extract/P3rExtract.csproj`, `Options.cs`, `Program.cs`, `tests/P3rExtract.Tests/{P3rExtract.Tests.csproj,OptionsTests.cs}`
- Modify: `docs/adr/0001-cue4parse-source.md` (create)

**Interfaces:**
- Produces:
  - `record ExtractOptions(string PaksDir, string OutDir, string AesKey)`
  - `static ExtractOptions ExtractOptions.Parse(string[] args, IReadOnlyDictionary<string,string?> env)` throws `OptionsException` with messages that never contain the key
  - CLI: `p3r-extract --paks <dir> --out <dir>`; reads `P3R_AES_KEY`

- [ ] **Step 1: Failing tests (xunit):** `missing_key_fails_without_echoing_anything`; `out_inside_paks_is_rejected`; `out_equal_to_paks_is_rejected`; `out_equal_to_P3R_EXTRACT_DIR_is_rejected`; `valid_options_parse`; `error_messages_do_not_contain_key` (set key `"0xDEADBEEF"`, force each failure, assert the text lacks it).
- [ ] **Step 2: Run** `dotnet test tools/p3r-extract/tests/P3rExtract.Tests` → FAIL.
- [ ] **Step 3: Implement `Options.cs`.** Then decide how CUE4Parse is obtained (NuGet package vs git submodule/vendored build). Check what actually works offline and record the choice and licence in ADR 0001. If neither works, stop and ask the owner; do not fall back to the old `Extractor` DLLs.
- [ ] **Step 4: Implement `Program.cs`:** open the paks with `EGame.GAME_UE4_27`, export the asset classes the recipe needs (JSON, textures as PNG, shader DXIL) into `--out`, mirroring the layout the pack recipe's `from` paths expect. Unit-test only option logic; the pak run is verified in Task 8.
- [ ] **Step 5: Run** the tests → PASS. **Commit** `feat(extract): fresh install-time extractor`.

### Task 8: Install script and end-to-end check

**Files:**
- Create: `scripts/install-assets.sh`, `scripts/tests/install-assets.test.sh`, `docs/install-assets.md`

**Interfaces:**
- Consumes: `p3r-extract` CLI (Task 7), `p3r-pack` CLI (Task 6)
- Produces: `scripts/install-assets.sh --paks <dir> --pack <dir>` (key from `P3R_AES_KEY`)

- [ ] **Step 1: Failing test script** (`bash scripts/tests/install-assets.test.sh`): missing `--paks` exits non-zero with usage; missing `P3R_AES_KEY` exits non-zero and prints no key; existing `--pack` dir is refused; a fake `p3r-extract` that fails leaves no pack dir.
- [ ] **Step 2: Run** the test script → FAIL (script missing).
- [ ] **Step 3: Implement** the script: `set -euo pipefail`, extract to a fresh temp dir under `$XDG_STATE_HOME/p3r-desktop/extract.XXXX`, run `p3r-pack`, then print the manifest entry count and the unknown count from `data/unknown.json`.
- [ ] **Step 4: Run** the test script → PASS. Write `docs/install-assets.md` (BYO assets, key via env, not committed).
- [ ] **Step 5: Verify against the real game** (owner runs, since it needs their pak and key): `P3R_AES_KEY=… scripts/install-assets.sh --paks "$P3R_PAKS_DIR" --pack ~/.local/share/p3r-desktop/pack`; expected: exit 0, then a small Rust check `Pack::open` succeeds. Report the result, including any recipe id that was missing.
- [ ] **Step 6: Whole-suite run:** `cargo test --workspace` and `dotnet test tools/p3r-extract/tests/P3rExtract.Tests`; both PASS. **Commit** `feat: install-assets pipeline`.

---

## Self-review notes

- Spec coverage: section 4.1 (extract, pack, data) → Tasks 1–7; section 5 manifest class rule, `measured/`, `unknown` → Tasks 1, 5; section 7 M0 → all; section 8 pure tests + skip-with-reason → Tasks 4, 8; section 10 pack errors → Tasks 2, 6. Not in this plan by design: renderer, UI, daemon, actions, golden tool (M1+).
- Types used across tasks (`Manifest`, `Entry`, `Class`, `Pack`) match their Interfaces blocks.
- Known risk: Task 7 depends on how CUE4Parse can be obtained; the plan stops and asks rather than reusing the old extractor.
