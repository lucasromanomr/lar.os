# Folders shared with members (shared_folders)

## Goal
A member's Files starts in their home folder (`member-home.md`) and sees nothing else. An
administrator can also give a member chosen folders of the server, such as the family photos,
each either read only or read & write. Plan item 5d.

## Behaviour
- Settings › Users › a member's menu › **Folders…** lists the folders shared with that member,
  each with an access choice (**Read only** / **Read & write**) and a remove button. Below the
  list, a picker walks the server's folders from the root down (the home folders under `Users`
  stay hidden); **Share "name"** adds the folder open in it, read only to start. Any folder at
  any depth can be shared. Saving replaces the member's list.
- In Files, the member finds them in the sidebar under **Shared with me**, named by the folder's
  own name (a read-only one says so). The member never sees where the folder lives on the server.
- Read only: list, open, preview, download, search inside it, copy out of it. Every change
  (upload, new folder, rename, move, delete, save, tags) answers `403 forbidden`, and Files does
  not offer one there: no upload or new-folder buttons, item menus keep only open, download,
  info and copy, change shortcuts do nothing, and the folder takes no drops.
- Read & write: everything the member can do in their home, inside that folder only.
- Administrators see the whole root anyway; the list only exists for members.

## How it works
- Table `shared_folders_grants` (id, user, path relative to the files root, writable), one row
  per member and folder. Saving keeps the id of every folder that stays, so open windows keep
  working.
- A grant's id is the folder's **space**. Every files route takes an optional `space=<id>`
  query parameter. The `Files` extractor (`api/src/files/homes.rs`) asks the server's
  `MemberHomes` for that member's files state: without a space, rooted at the home folder;
  with one, rooted at the granted folder, looked up on every request, so removing a grant takes
  effect at once. A space that is not the member's answers `404`; a malformed one `400`.
- The web client writes a path inside a shared folder as `::<id>/rest` (`web/src/api/spaces.ts`)
  and turns it into `path=rest&space=<id>` on the wire, so the Files app keeps one path string
  per location. Moving between two spaces is refused in the client (`files_cross_space`); copy
  and delete instead.

## Rules and edge cases
- The whole files root cannot be shared (`shared_folders_root`), nor the members' home folders
  under `Users` (`shared_folders_homes`): that would hand one member another's files.
- The same folder twice and more than 100 folders per member are refused.
- A shared folder that was renamed or deleted on disk answers `404` until the administrator
  fixes the list.
- Removing a member removes their grants (`ON DELETE CASCADE`).
- Known limit: what a member deletes in a read & write shared folder goes to the server's Trash,
  which only administrators see; the member's own Trash lists only items from their home.

## API
- `GET /api/v1/account/shared-folders` → the signed-in member's folders
  `[{ "id": 1, "path": "", "name": "Media", "writable": false }]` (empty for administrators;
  `path` is never shown to members).
- `GET /api/v1/shared-folders/users/{id}` and `PUT` with `{ "folders": [{ "path": "Media",
  "writable": false }] }` (administrators only) read and replace a member's list.
