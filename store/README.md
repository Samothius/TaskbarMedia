# Publishing Taskbar Media to the Microsoft Store

Everything needed for the submission lives in this folder:

| File | What it is |
| --- | --- |
| `AppxManifest.xml` | MSIX manifest (`runFullTrust` desktop app, `windows.startupTask` extension, Win10 1809+ / Win11). |
| `build-msix.ps1` | Stages `..\dist\TaskbarMedia.exe` + assets, packs with `makeappx`, optional dev signing. |
| `build-tiles.ps1` | Regenerates every PNG in `Assets/` from `..\assets\app-icon.svg` (+ wordmark, `-Preview` contact sheet). |
| `Assets/` | Store tiles, app-list icons, splash screen (generated from `app-icon.svg`). |
| `Screenshots/` | Four 1920×1080 listing screenshots. |
| `STORE-LISTING.md` | Name, descriptions, features, "What's new", keywords, category, age rating answers. |

## Before the upload (one-time, needs the account owner)

1. Create a **Partner Center** developer account at <https://partner.microsoft.com/dashboard> with the
   Microsoft account you want the app under. Individual accounts cost a one-time **$19**; you need a
   verified identity (ID + selfie) and a completed **tax profile** and **payout** section (even for a
   free app).
2. **Reserve the app name** (any name works; the display name is "Taskbar Media"). After reserving,
   Partner Center → *Product management → Product identity* shows:
   - **Package/Identity/Name** → e.g. `12345Samothius.TaskbarMedia` (use as `-IdentityName`)
   - **Package/Identity/Publisher** → e.g. `CN=1A2B3C45-...` (use as `-Publisher`)
3. Build the submission package with those real values (the Store re-signs it — do **not** pass `-Sign`):

   ```powershell
   cd store
   .\build-msix.ps1 -IdentityName "<Name from Partner Center>" -Publisher "<Publisher from Partner Center>"
   ```

## Reserved identity (already done, 20 Dec 2026)

Partner Center product **Taskbar Media**, Store ID `9N3N4W3B29P6`:
`-IdentityName "Samothius.TaskbarMedia" -Publisher "CN=6030342A-5063-4612-AF22-9DF314F4E9F9"`
(PFN `Samothius.TaskbarMedia_zjnhpppr835g`, publisher display name `Samothius`). Build with these:

```powershell
cd store
.\build-msix.ps1 -IdentityName "Samothius.TaskbarMedia" -Publisher "CN=6030342A-5063-4612-AF22-9DF314F4E9F9"
```

## In Partner Center

1. **Product management → Packages** → upload `store\out\TaskbarMedia_3.7.1.0_x64.msix` and wait for
   validation (should pass; if a field is flagged, fix the manifest and bump the version).
2. **Pricing and availability** — "Free", markets as desired, no trial/ads.
3. **Store listing** — copy from `STORE-LISTING.md`; upload `Screenshots/01-mixer.png` (primary),
   `02-menu.png`, `03-visualizers.png`, `04-tiny.png`; images for the logo fields come from the
   package.
4. **Properties** — Category: *Personalization* (alternative: *Utilities & tools*); age rating
   questionnaire: no to every content question → 3+; **Privacy policy** is not required when the app
   collects nothing, but the "Does the app access personal data" question must be answered "No"
   (see `PRIVACY.md` if a link is requested anyway).
5. **Submission** → it enters certification (usually a few hours to 3 business days). Watch the
   **Submission status** page for reviewer notes; typical requests for a utility like this are a
   missing description detail, not code.

## Notes / gotchas

- The package identity in the manifest **must** match Partner Center exactly or the upload is rejected
  before certification.
- Store packages are signed by Microsoft; a plain `build-msix.ps1` run (unsigned) is what you upload.
  `-Sign` exists only for local sideloading, and trusting the dev certificate needs an **elevated**
  PowerShell (`Import-Certificate` to `Cert:\LocalMachine\Root`).
- Loose-folder testing works without admin in developer mode:
  `Add-AppxPackage -Register store\stage\AppxManifest.xml` (this is how the packaged behaviour was
  verified: startup task + settings).
- Autostart in the packaged build uses `Windows.ApplicationModel.StartupTask` (state lives in
  `HKCU\...\AppModel\SystemAppData\<family name>\TaskbarMediaStartup`), not the registry Run key.
- `build-msix.ps1` leaves `stage/` and `out/` in this folder; delete them before archiving.
- The Windows App Certification Kit (`appcert.exe`) needs an elevated shell; it was not run locally.
  The Store runs its own certification on upload, and the package already validates with `makeappx`
  and installs/runs as a registered package.
