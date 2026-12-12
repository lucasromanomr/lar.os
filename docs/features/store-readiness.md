# Store installation checks

A person deciding what to install needs to know which version was tested, how
much data may cross the network and when the app can be opened.

## Reviewed images

Only the bundled catalog can supply a verification record. Tie it to the app id,
version, exact Compose text and published web port. Show the reviewed image
reference, index digest and platform manifests with the date of the review.
Record an install date per architecture only after installing that exact image
through LarOS and opening its page. A manifest alone proves availability on the
review date. A restore needs a separate successful test. The reference directory
and outside stores never inherit these results, even if the app name matches.

A change to a recipe invalidates its evidence. The offline server test suite
checks the bindings and release metadata. On installer, recipe or image changes,
the Docker job also publishes the current plan results and recorded dates for
each platform to the CI summary. A plan check never refreshes a test date. Refresh manifest sizes with
`python3 scripts/inspect-store-images.py` using Docker Buildx and PyYAML. Review
the resulting diff. The tool can carry forward test dates only for an unchanged
recipe and image. It cannot grant installation or restore credit automatically.

## Transfer estimate

Open the install sheet without waiting for registry access. Load the server
architecture, free space on Docker's filesystem and estimated compressed layer
transfer independently of the install action. Match the registry digest of a
version tag against the reviewed index before using the snapshot. A pinned
digest already identifies its content. Deduct known cached layers using local
image configuration ids and the corresponding reviewed layer digests. Other
cached layers can reduce the real download. Missing metadata, offline tag
checks and inaccessible filesystems must show an unknown value. An exact cache
hit can show zero bytes. Extracted layers and future app data need additional
space, so this estimate alone cannot decide whether the installation will fit.

## Opening the app

For a bundled Store install, keep the job in Preparing after Compose starts
while waiting for an HTTP response. Bind each probe to the running app's own
Compose project, service and TCP port as published by Docker. Use only HTTP on
IPv4 loopback and the fixed launch path declared in the recipe. Never follow a redirect or send credentials.
Accept a successful status or an explicitly expected local redirect to setup or
login. A recipe with HTTP authentication can explicitly accept a 401 challenge.
An absent mapping, an unexpected redirect or a failing status cannot
declare the page ready.

Use a finite deadline. A slow page leaves the installation and its data in place,
records a warning in the job log and offers diagnostics. Do not restart or
reinstall the container in response to a probe. Recheck on subsequent app
overviews and allow the user to retry. Docker state remains visible separately
from the shared opening state used by the Store, app icons, Apps and activity
banner. Receiving a web response says nothing about background indexing or
other long-running work inside an app.
