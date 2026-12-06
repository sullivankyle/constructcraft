# Microsoft Store package (MSIX)

ConstructCraft is published in the Microsoft Store (Store ID `9N1CS68Z2KXH`,
<https://apps.microsoft.com/detail/9N1CS68Z2KXH>) as an MSIX package: the same
`constructcraft.exe` and `ccad.exe` as the `.zip` and the `.msi`, the documents, the sample
project and the logos of `Assets/`.

- `AppxManifest.xml.in`: the manifest template. One full trust application, ConstructCraft
  (Start entry, `.ccad` file association), whose one execution alias is a console alias for
  `ccad.exe`, so `ccad` runs in the terminal that started it (an application has only one
  alias extension, so there is no `constructcraft` alias). `ccad` must not be an
  application of its own: Partner Center refuses an application with `AppListEntry="none"`
  (a "headless" app) unless the publisher has the HeadlessAppBypass waiver. The `Resources` list (the
  interface's languages) is filled in by the build script.
- `Assets/`: the logos, made from `assets/icons/app-icon.png` by `make-assets.ps1`. Run it again
  only when the app icon changes (`pwsh packaging/windows/msix/make-assets.ps1`) and commit the
  PNGs.
- `../build-msix.ps1`: stages the files, fills the manifest, indexes the logos in
  `resources.pri` (`makepri`) and packs the package (`makeappx`, which also validates the
  manifest). A `.msixupload` output is the `.msix` in a ZIP archive, what Partner Center takes.
  The package is not signed: the Store signs what is uploaded.

The app knows when it runs from the Store package (its executable is under a `WindowsApps`
folder): it never checks for updates, *Check for Updates* says that the Store updates it, and
the automatic check preference is hidden.

## Repository variables

The release workflow (`.github/workflows/release.yml`) builds
`constructcraft-<tag>-x86_64.msixupload` and attaches it to the GitHub release when these
repository variables (Settings > Secrets and variables > Actions > Variables) are set; without
them it skips the package with a warning. They come from Partner Center > the app > Product
management > **Product identity**:

| Variable | Partner Center field | Example |
|---|---|---|
| `MSIX_IDENTITY_NAME` | Package/Identity/Name | `12345Publisher.ConstructCraft` |
| `MSIX_PUBLISHER` | Package/Identity/Publisher (the whole `CN=...` string) | `CN=01234567-89AB-CDEF-0123-456789ABCDEF` |
| `MSIX_PUBLISHER_DISPLAY_NAME` | Package/Properties/PublisherDisplayName | `ConstructCraft` |

The values live only in the repository variables, never in committed files. Non-ASCII
characters (an accented publisher name) are fine: the manifest is written as UTF-8.

## Building locally

Needs PowerShell 7 (`pwsh`) and the Windows SDK (`makeappx.exe` and `makepri.exe`; the script
takes the newest `C:\Program Files (x86)\Windows Kits\10\bin\<version>\x64`, or `-SdkBin`).

```powershell
cargo build --release -p cc_app -p cc_cli
pwsh packaging/windows/build-msix.ps1 -Version 1.2.3 -BinDir target/release `
  -IdentityName Test.ConstructCraft -Publisher "CN=ConstructCraft Test" `
  -PublisherDisplayName ConstructCraft -OutFile dist/constructcraft.msix
```

The version may be a tag (`v1.2.3`); a `-pre` or `+build` suffix is left out and the package
version is `1.2.3.0` (the Store keeps the fourth part for itself, so it is always 0). CI packs
the manifest with placeholder executables on every push (`msix` job of `ci.yml`).

## Trying the package before the Store

Windows installs only signed packages, so sign a local build with a throwaway certificate whose
subject is exactly the `-Publisher` value:

```powershell
$cert = New-SelfSignedCertificate -Type Custom -Subject "CN=ConstructCraft Test" `
  -KeyUsage DigitalSignature -FriendlyName "ConstructCraft MSIX test" `
  -CertStoreLocation Cert:\CurrentUser\My `
  -TextExtension @("2.5.29.37={text}1.3.6.1.5.5.7.3.3", "2.5.29.19={text}")
$password = ConvertTo-SecureString -String "test" -Force -AsPlainText
Export-PfxCertificate -Cert $cert -FilePath test.pfx -Password $password
signtool sign /fd SHA256 /f test.pfx /p test dist/constructcraft.msix
signtool verify /pa dist/constructcraft.msix   # fails until the certificate is trusted
```

Trusting it needs an administrator: import the certificate (`Export-Certificate` of `$cert`,
a `.cer`) into **Local Machine > Trusted People**, then install with
`Add-AppxPackage dist/constructcraft.msix`. Remove both afterwards
(`Get-AppxPackage *ConstructCraft* | Remove-AppxPackage`, and the certificate). Do not trust a
test certificate on a machine you do not own.

What to check: ConstructCraft in Start, `.ccad` files open with it, `ccad --help` runs from
a new terminal, *Check for Updates* says the Store updates the app, and
`ccad mcp` / `constructcraft --mcp` start the MCP server. Packaged apps write their AppData
to a per-package location, so preferences and recovery files are separate from those of an MSI
or `.zip` copy.

## Publishing

1. Push the release tag; the release workflow attaches `constructcraft-<tag>-x86_64.msixupload`.
2. Partner Center > the app > a new submission > Packages: upload that file, then fill the
   listing and submit. The Store signs the package and updates installed copies.
