# ADR 0001: CUE4Parse comes from NuGet

Status: accepted (2026-11-28).

`tools/p3r-extract` reads the owner's pak files with CUE4Parse. The package `CUE4Parse`
(version pinned in `tools/p3r-extract/P3rExtract.csproj`) restores from NuGet and the tool builds
against it with no vendored binaries and no dependency on the older `Extractor`.
`CUE4Parse-Conversion` (same version) turns grabbed files into PNG and GLB; pin both together.
The package is Apache-2.0 per its nuspec; re-check before any release.

Consequences: .NET SDK and network access are needed only when installing assets, never at runtime.
The AES key is read from `P3R_AES_KEY` and is never stored or printed.
