# Fired Client — Microsoft sign-in

Fired Client follows the Microsoft authentication flow used by the original Fired launcher (MSMC 5.0.5).

- Public client ID: `00000000402b5328` (the vanilla Minecraft Launcher application).
- Authorization and token endpoints: `login.live.com/oauth20_authorize.srf` and `login.live.com/oauth20_token.srf`.
- Redirect: a temporary localhost callback opened by the launcher's system browser.
- No Fired/Mako Entra app registration, client secret, Node.js runtime, or environment variable is required.

After Microsoft returns the authorization code, Fired Client exchanges it for Microsoft tokens, authenticates with Xbox Live and XSTS, obtains a Minecraft access token, and checks Java Edition ownership before saving the refresh token in the operating system keychain.

The optional device-code sign-in remains available as a separate modern OAuth path. The default sign-in reproduces the original MSMC authorization-code flow.
