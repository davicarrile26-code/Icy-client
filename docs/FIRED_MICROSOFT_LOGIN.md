# Fired Client — Microsoft sign-in

The Microsoft consent/sign-in page gets the displayed application name from the Microsoft Entra app registration behind the OAuth Client ID. Changing launcher labels cannot rename that registration.

## One-time Microsoft setup

1. Open the Microsoft Entra admin center and create an App registration named **Fired Client**.
2. Choose the supported account type that includes personal Microsoft accounts (Minecraft Java players commonly use personal Microsoft accounts). If the launcher should also support work/school accounts, choose the option that includes both organizational and personal Microsoft accounts.
3. Configure it as a public client / native application and enable the public-client flow required for device-code sign-in.
4. Do not create or ship a client secret. A desktop public client uses its Client ID; a secret embedded in the launcher would not be secret.
5. Copy the app's **Application (client) ID** GUID.

## Configure a Windows build

The launcher now prefers `FIRED_MSA_CLIENT_ID`. Set it to the GUID from the Fired Client registration before starting the launcher:

```powershell
$env:FIRED_MSA_CLIENT_ID = "YOUR-FIRED-CLIENT-ID"
& ".\Fired Client.exe"
```

For a build-time default, set the same variable in the shell before running the build command. The launcher still recognizes the old `MAKO_MSA_CLIENT_ID` variable as a migration fallback, but new Fired builds should use `FIRED_MSA_CLIENT_ID`.

**Important:** Until a real Fired Client Client ID is configured, the launcher falls back to its existing built-in registration. In that state Microsoft may still display the old registered app name. This repository change does not create or verify the Entra registration itself.
