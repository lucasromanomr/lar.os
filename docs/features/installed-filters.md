# Finding installed apps

The Apps window has a search field and a state picker above its list. They sit in
the sidebar on wide layouts and above the first screen on a phone. Search matches
a display name or app identifier, ignoring accents, case and outer whitespace.
Use both controls together. Clear the search to keep the state filter, or reset
both controls when there are no matches.

The list follows the same live inventory, job events and update notices as the
app badges. Running and stopped follow app presence. An active job takes priority,
including installations with no inventory entry yet. In progress includes these
jobs and the initial preparation of a page. Needs attention includes partial,
restarting, unavailable, unknown and error states. Updates shows any installed
app with a reported update, regardless of whether it is running.

Only filter the app rows. Keep Other containers available separately. Searching
or receiving events must never open a row or redirect commands to a different
app. Leave the current details pane in place even if the app no longer matches.
On phones, returning to the list preserves the search and state. These choices
last for the lifetime of the window. They need no saved preferences or extra
requests to Docker.
