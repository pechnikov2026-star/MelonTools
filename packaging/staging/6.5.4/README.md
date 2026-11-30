# Release metadata staging for 6.5.4

Generated from real artifacts in `/Volumes/Z Slim/MelonTools/delivery/6.5.4`. This directory is a **draft**:
the committed manifests still describe the last published release.

Do not publish or tag until a human has:

1. uploaded the matching artifacts to a **draft** GitHub release;
2. verified every hash below against the downloaded assets;
3. copied these files over the committed manifests
   (`homebrew/Casks/melon-tools.rb` and `winget/*.yaml`);
4. appended `PACKAGING_README.section.md` to `packaging/README.md` and updated
   the README "what's new" headings to 6.5.4;
5. run `python3 scripts/verify_release_checksums.py --version 6.5.4` and
   `python3 .github/scripts/docs_lint.py --release 6.5.4`;
6. reviewed `docs/RELEASE_ACCEPTANCE.md`.

If any artifact is rebuilt, regenerate this directory; never hand-edit a hash.

## SHA-256

```
564541ca6205c5ac167ed619ec9a94a2a739ca6f76d9c55480797474a2e1f2a1  MelonTools-6.5.4-setup.exe
cb2162581c4d741e7cbd1fb22a410fe7b25e901d3d5dbabe457dd45e5c111ae3  MelonTools-6.5.4-win-x64-portable.exe
cb2162581c4d741e7cbd1fb22a410fe7b25e901d3d5dbabe457dd45e5c111ae3  MelonTools-6.5.4-win-x64.exe
9090f3d4e4afeec479e43c5099c19e21825611400022c61ab622e91d8b18df4f  MelonTools-6.5.4.dmg
```
