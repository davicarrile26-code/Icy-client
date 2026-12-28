# Icy Client — Microsoft and offline accounts

Icy Client supports two distinct account types.

## Microsoft account (online mode)

The launcher uses Microsoft's **device-code OAuth flow** with the public Minecraft Launcher client ID:

- Client ID: `00000000402b5328`.
- Device-code request: `login.live.com/oauth20_connect.srf`.
- Token polling and refresh: `login.live.com/oauth20_token.srf`.
- The user opens Microsoft's verification page and enters the one-time code shown by Icy Client.
- No per-install `redirect_uri`, localhost callback, client secret, or Icy-specific Entra app registration is required.

After Microsoft issues tokens, the client authenticates with Xbox Live and XSTS, obtains a Minecraft access token, checks Minecraft: Java Edition ownership, and stores the refresh token in the operating system keychain.

The launcher deliberately uses device-code sign-in for this flow. This avoids the dynamic localhost `redirect_uri` mismatch that can occur with a client registration that does not allow the requested callback URI. The older browser authorization-code implementation remains in the authentication crate but is not selected by the normal launcher sign-in action.

## Offline account (offline mode only)

A player can add a local profile by entering a Minecraft nickname. Icy Client creates the standard deterministic offline UUID and starts the game without Microsoft authentication.

Offline profiles are intended for single-player and servers configured with `online-mode=false`. They do **not** provide a valid Mojang/Microsoft session and cannot join online-mode servers.

## Security notes

- Microsoft access and refresh tokens are handled as secrets and saved refresh tokens use the operating system keychain.
- The offline nickname is a local identity only; it does not prove ownership of that Minecraft name.
- Never share Microsoft verification codes or account tokens with anyone.
