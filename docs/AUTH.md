# Microsoft sign-in setup

Every third-party launcher needs its own Azure application, and Mojang must approve it before it can call Minecraft services.

1. Go to https://portal.azure.com → **Microsoft Entra ID → App registrations → New registration**.
   - Name: `Zmtq Launcher`
   - Supported account types: **Personal Microsoft accounts only**
   - Redirect URI: leave empty.
2. In the new app: **Authentication → Advanced settings → Allow public client flows → Yes** (this enables the device-code flow the launcher uses). Save.
3. Copy the **Application (client) ID**.
4. Apply for Minecraft API access for that client ID through Mojang's form (search "Minecraft Java Edition API access request" on the Minecraft help site / feedback site). Until it's approved, sign-in stops at the "Minecraft services refused the login" step.
5. In Zmtq Launcher: **Settings → Microsoft sign-in →** paste the client ID.

How it's stored: the launcher never sees your password (you type it on Microsoft's page). It keeps only Microsoft's refresh token, in Windows Credential Manager (`ZmtqLauncher` entries). The access token lives in memory and is hidden in logs.
