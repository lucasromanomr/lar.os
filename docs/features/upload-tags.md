# Automatic tags for incoming files

Open the folder menu in Files and choose **Automatic tags**. Each rule assigns
one existing tag colour to the last filename extension. For example, the rule
`pdf → blue` matches both `bill.PDF` and `bill.2026.pdf`. It does not match
`bill.pdf.zip`, an extensionless name or `.pdf`. The editor shows a sample and
lets you test any filename against the draft without saving or changing files.
Save to enable the set. Removing a rule affects only future uploads.

- The rules apply to files uploaded directly into this folder. They do not
  apply recursively, revisit existing entries or trigger on edits, renames,
  copies or manual tags. No rule can move, delete or execute anything.
- A single upload and a completed resumable upload share the same final write.
  Apply the tag once to the private staged file after the last byte and before
  atomic publication. Keep existing colours on replacement when adding a tag.
  Missing or unreadable rules and a failed tag write never reject file data.
- Rules are kept on the folder, in a user extended attribute scoped to the
  Files root or the member's account. They survive a folder rename. Disks
  without extended attributes cannot enable automatic tags. Shared views,
  aliases and administrator access into member homes cannot read or save
  another user's rules.
- Up to 16 unique, case-insensitive extensions per folder, each one to sixteen
  ASCII letters or digits. No wildcards, commands or paths. One colour per
  extension. Existing manual tags and the Tags sidebar remain available.

## Files API

`GET /api/v1/files/upload-tags?path=Documents` lists the current rules.
`PUT` at the same URL replaces the list with a JSON array of objects such as
`{"extension":"pdf","color":"blue"}`. An empty array removes the rules.
`POST /api/v1/files/upload-tags/preview?name=invoice.pdf` accepts that draft
array and returns the matching colour or JSON null. It never reads a file.
