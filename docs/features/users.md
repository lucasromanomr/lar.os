# Users (users)

## Goal
Let a family or a small team share one LarOS: each person signs in with their own name and
password, and only administrators change the server. Plan item 5d, second slice after
[Account](account.md).

## Roles
- **Administrator**: everything, as before, plus the list of accounts. The first account (made by
  the setup screen) is an administrator; every account that existed before roles arrived
  becomes one too.
- **Member**: their own Account page (name, photo, password, sessions) and the desktop: the
  icons of the apps an administrator granted them (`app-access.md`), widgets of the server's
  state, the shortcuts and the wallpaper, and Files inside their own home folder
  (`member-home.md`) plus the folders shared with them (`shared-folders.md`). They cannot change settings, apps, the desktop layout, network or
  anything else of the server.

What members may call is one allow list on the server (`auth::member_may`): their account under
`/api/v1/account`, Files under `/api/v1/files` (rooted at their home folder), and reading what
the desktop shows (system summary and metrics, settings, wallpaper, desktop layout, shortcuts
and their icons, the list and usage of the apps granted to them).
Everything else answers `403 forbidden`. A new route is for administrators until it is added
there, so a forgotten route can never leak to members. The web UI hides what members cannot use
(Store, Apps, Terminal, Monitor, and every Settings page except Account and Files); the server's
check is what protects, the UI only avoids buttons that would fail.

## What administrators see
Settings › **Users** lists every account (administrators first, then by name) with photo, name,
user name and role. The signed-in administrator's own row says "You" and has no actions; it
changes in Account. Each other row has a menu:
- For members, **Apps…** (`app-access.md`) and **Folders…** (`shared-folders.md`).
- **Make administrator / Make member**.
- **Set a new password…** for someone who forgot theirs. Every browser signed in as them is
  signed out.
- **Remove user**, after a confirmation. Their account, photo and sessions go; files and apps stay.

**Add user** asks for a user name, a first password and the role.

## Rules
- User names follow the sign-in rules (3 to 32 of `a-z 0-9 _ . -`, stored lowercase):
  `users_name_invalid`; a name in use is `users_name_taken` (`name`).
- Passwords need 8 characters: `users_password_too_short` (`min`).
- Nobody changes their own role (`users_change_own_role`), removes their own account
  (`users_delete_self`) or resets their own password here (`users_reset_own_password`: Account
  asks for the current one).
- The server always keeps an administrator (`users_last_admin`). The check is part of the same
  database statement as the change, so two administrators demoting or removing each other at the
  same moment cannot both succeed.
- A role change applies to the next request of that person: the role is read with the session.

## API (administrators only)
| Method and path | Body | Answer |
|---|---|---|
| `GET /api/v1/users` | | `UserDto[]` |
| `POST /api/v1/users` | `{ username, password, role }` | 201 `UserDto` |
| `PATCH /api/v1/users/{id}` | `{ role }` | 204 |
| `POST /api/v1/users/{id}/password` | `{ password }` | 204 |
| `DELETE /api/v1/users/{id}` | | 204 |
| `GET /api/v1/users/{id}/avatar` | | the photo |

`GET /api/v1/auth/status` and the sign-in answers carry the user's `role` (`admin` or `member`).

An administrator can also turn off another user's two-factor authentication when they lost
their phone and recovery codes (see [two-factor.md](two-factor.md)).

## Storage
`auth_users.role` (`admin` or `member`, default `admin` for the accounts made before it).

## Next
- Folders and apps an administrator shares with members.
- Each member's own desktop layout and appearance.
