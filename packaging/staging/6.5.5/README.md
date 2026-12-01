# Release metadata staging for 6.5.5

Generated from real artifacts in `/home/runner/work/MelonTools/MelonTools/release-assets`. This directory is a **draft**:
the committed manifests still describe the last published release.

Do not publish or tag until a human has:

1. uploaded the matching artifacts to a **draft** GitHub release;
2. verified every hash below against the downloaded assets;
3. copied these files over the committed manifests
   (`homebrew/Casks/melon-tools.rb` and `winget/*.yaml`);
4. appended `PACKAGING_README.section.md` to `packaging/README.md` and updated
   the README "what's new" headings to 6.5.5;
5. run `python3 scripts/verify_release_checksums.py --version 6.5.5` and
   `python3 .github/scripts/docs_lint.py --release 6.5.5`;
6. reviewed `docs/RELEASE_ACCEPTANCE.md`.

If any artifact is rebuilt, regenerate this directory; never hand-edit a hash.

## SHA-256

```
b2e6b1be836370e1016278af26ac648eeac655799a718745bb91cedef5df4617  MelonTools-6.5.5-setup.exe
29ab389db9fbd0a11195773e073610639895a5cf588a2a33bbdd5dd0e3902aeb  MelonTools-6.5.5-win-x64-portable.exe
29ab389db9fbd0a11195773e073610639895a5cf588a2a33bbdd5dd0e3902aeb  MelonTools-6.5.5-win-x64.exe
67688f5409e34ed6bf251bb7bff3726e1afe2917978d1284aec7466b172a88fe  MelonTools-6.5.5.dmg
```
