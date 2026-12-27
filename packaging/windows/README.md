# Windows installer

Build a traditional per-user interactive Setup.exe using Inno Setup 6.3 or later (6.7.x recommended). The English/Russian installer shows the license and prerequisite guidance, lets the user choose the install location, optionally adds the installation directory to the current user's PATH, and registers an uninstall entry and Start menu shortcuts. It does not alter the system PATH, download dependencies, or elevate privileges.

From the repository root in PowerShell:

```powershell
cargo build --locked --release --target x86_64-pc-windows-msvc
.\packaging\windows\build.ps1 -Version 0.1.0 -BinaryPath target\x86_64-pc-windows-msvc\release\iu7fmt.exe -OutputDir dist -Architecture x64
```

Output: `dist/iu7fmt-0.1.0-windows-x64-setup.exe`. The build wrapper verifies the executable is a Windows PE binary for the selected architecture. The x64 package also supports x64 emulation on Windows 11 ARM64. For a native ARM64 compilation, use `aarch64-pc-windows-msvc` and `-Architecture arm64`; compile the installer with Inno Setup on an x64 Windows runner.

The installer contains IU7fmt, documentation and the local CodeChecker setup helper only. LLVM 19+ and the reference CodeChecker remain external prerequisites. Original CodeChecker is not redistributed because its redistribution license was not provided. Setup explains these requirements before installation.

## Silent installation and smoke test

```powershell
Start-Process .\dist\iu7fmt-0.1.0-windows-x64-setup.exe -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/SP-' -Wait
& "$env:LOCALAPPDATA\Programs\IU7fmt\iu7fmt.exe" --version
& "$env:LOCALAPPDATA\Programs\IU7fmt\iu7fmt.exe" --help
```

Check PATH in a new terminal; existing terminal processes require reopening. Use the standard Apps settings or uninstall executable to remove IU7fmt. The uninstall routine removes only the PATH segment previously added and recorded by this installer. External prerequisites and user data remain.

No Authenticode certificate is configured. The installer will be unsigned unless signing is added; Windows SmartScreen may show a warning.
