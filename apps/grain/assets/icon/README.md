# GRAIN's icon

`grain.svg` is the icon source. Derived raster and platform bundle files live beside it so building
GRAIN needs no SVG renderer on Linux, macOS, or Windows:

| File | For |
|---|---|
| `grain-<side>.png`, 16 to 1024 | The Linux package's `icons/` (16 to 512), which `install-desktop-entry.sh` installs into the user's hicolor theme |
| `grain.ico` | `grain.exe`, through `grain.rc` (`apps/grain/build.rs`), and the Windows installer (`SetupIconFile`) |
| `grain.icns` | The macOS app's `Resources`, named by `CFBundleIconFile` |
