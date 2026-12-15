# WiseMann UI strings — English (en). Fluent syntax: https://projectfluent.org
# Voice: plain, direct, calm. Sentence case. No "please", no "successfully", no exclamation marks.

app-name = WiseMann
app-tagline = Ask your documents. Get cited answers. Nothing leaves your computer.

## Sidebar
nav-collections = Collections
nav-new-collection = New collection
nav-history = History
nav-templates = Templates
nav-settings = Settings
nav-collapse = Collapse sidebar
nav-expand = Expand sidebar
status-offline = Offline · nothing leaves this device
status-model = Model
status-indexed = { $count ->
    [one] { $count } file indexed
   *[other] { $count } files indexed
}

## Ask
ask-placeholder = Ask about the files in { $collection }
ask-send = Ask
ask-stop = Stop
ask-searched = Searched { $count } documents
ask-thinking = Reading your documents…
ask-not-found-title = Not found in your documents
ask-not-found-body = No passage in { $collection } answers this. WiseMann answers only from your files. Try different words, or add the files that would.
ask-strict-on = Strict citations: on
ask-careful-on = Careful: on
ask-careful-off = Careful: off
ask-careful-d = Double-checks each answer against its passages before showing it. A couple of seconds slower; switch off for faster answers that may accept a wrong premise in your question.
set-careful = Careful mode
set-careful-d = Double-checks each answer against its passages before showing it. A couple of seconds slower. Switch off for faster answers that may accept a wrong premise in your question.
ask-compare = Compare side by side
ask-export = Export with citations
ask-copy = Copy
ask-copied = Copied
ask-filter-type = All file types
ask-filter-date = Any date
sources-title = Sources
source-open = Open at this passage
source-page = Page { $page }
source-recognised = Recognised from a scan, may contain mistakes
source-missing = { $count ->
    [one] 1 document has no matching clause
   *[other] { $count } documents have no matching clause
}

## Collections
collection-files = { $count ->
    [one] { $count } file
   *[other] { $count } files
}
collection-passages = { $count } passages
collection-updated = Updated { $when }
collection-add = Add folder or files
collection-reindex = Re-index all
collection-delete = Delete collection
collection-delete-confirm = Delete { $name }? Your files stay where they are; only the index is removed.
collection-rename = Rename
source-folder = Folder, includes subfolders
source-file = Single file
source-watching = Watching
status-up-to-date = Up to date
status-updating = Updating
status-needs-ocr = { $count ->
    [one] 1 page needs OCR
   *[other] { $count } pages need OCR
}
status-failed = Couldn't read
status-unsupported = File type not supported
indexing-progress = Indexing { $count } changed files
indexing-paused = Indexing paused
connect-title = Connect a source
connect-body = Connectors copy files into this collection's local index. Your documents are never uploaded anywhere.

## Onboarding
onboarding-welcome-title = Your documents, answered privately
onboarding-welcome-body = WiseMann reads the files you choose and answers questions about them, with a citation for every claim. It runs on this computer and works offline.
onboarding-start = Get started
onboarding-models-title = Pick the models that fit this computer
onboarding-models-body = WiseMann checked your hardware. After the download, no internet connection is needed.
onboarding-recommended = Recommended
onboarding-too-big = Needs about { $gb } GB of memory. It will run slowly on this computer.
onboarding-download = Download and continue
onboarding-use-existing = Already use LM Studio or Ollama? Connect it instead
onboarding-first-collection-title = Make your first collection
onboarding-first-collection-body = A collection is a set of folders you ask questions about, like "Contracts 2026" or "HR policies".
onboarding-choose-folder = Choose a folder
onboarding-done = Start asking

## Models
models-title = AI models
models-answer = Answer model
models-search = Search model
models-backend = Engine
backend-builtin = Built-in (llama.cpp)
backend-lmstudio = LM Studio
backend-ollama = Ollama
backend-openai = Other OpenAI-compatible server
model-download = Download
model-downloading = Downloading { $percent }%
model-loaded = Loaded
model-unload = Unload
model-remove = Remove
model-speed = ~{ $wps } words/sec
model-size = { $gb } GB

## Settings
settings-general = General
settings-appearance = Appearance
settings-privacy = Privacy
settings-shortcuts = Keyboard shortcuts
settings-about = About
theme-light = Light
theme-dark = Dark
theme-system = System
language = Language
privacy-encrypt = Encrypt collections
privacy-encrypt-desc = Key kept in your system keychain
privacy-strict = Answer only with citations
privacy-strict-desc = Say "not found" instead of guessing
privacy-network = Allow network access
privacy-network-desc = Only for model downloads and connectors you turn on
privacy-telemetry = Send anonymous usage data
privacy-telemetry-desc = Off. WiseMann never sends anything unless you turn this on.
api-local = Local API and MCP
api-local-desc = Lets other tools on this computer ask your collections. Bound to localhost.

## Errors and states
error-model-missing-title = No model loaded
error-model-missing-body = Download a model or connect LM Studio or Ollama to start asking.
error-out-of-memory = The model ran out of memory. Try a smaller model or close other apps.
error-file-locked = { $file } is open in another app. WiseMann will retry when it's closed.
error-disk-full = Not enough disk space to finish the download. Free { $gb } GB and try again.
error-backend-unreachable = Can't reach { $backend } at { $url }. Is it running?
action-retry = Try again
action-cancel = Cancel
action-save = Save
action-close = Close
action-learn-more = Learn more
empty-collections-title = Start your first collection
empty-collections-body = Add a folder of documents and ask anything about them.
empty-history-title = No questions yet
empty-history-body = Questions you ask appear here, so you can return to an answer and its sources.

## Agents and command line
action-system_info-desc = Show this Mac's chip, memory and free disk space.
action-agent_status-desc = Show whether other apps and the command line may use WiseMann.
cli-agent-access-off = Other apps and the command line can't use WiseMann yet. Turn it on in Settings › Agents & CLI.
cli-not-running = WiseMann isn't running. Open the app, or start it with: wisemann daemon
cli-status-on = WiseMann is running. Version { $version }.
cli-denied = WiseMann didn't allow that. Check Settings › Agents & CLI.

action-settings_get-desc = Show WiseMann's settings.
action-update_status-desc = Say whether a newer version of WiseMann is out. Only when "Check for updates" is on; it asks GitHub at most once a day and never downloads anything.
action-settings_set-desc = Change settings, for example the theme or the language. WiseMann asks you first.
action-agent_client_list-desc = List the apps and scripts that have connected, and whether you approved them.
action-agent_activity_list-desc = Show what other apps did recently: when, which app, which action and how it ended. Never your document text.
action-agent_client_approve-desc = Approve an app so it can use WiseMann.
action-agent_client_remove-desc = Remove an app's approval.
action-agent_activity_clear-desc = Clear the list of recent activity.
action-confirmation_list-desc = List the actions waiting for your answer.
action-confirmation_answer-desc = Allow or refuse an action that is waiting for your answer.
cli-client-approved = approved
cli-client-waiting = waiting for your approval
cli-no-clients = No app has connected yet.
cli-no-activity = Nothing yet.
cli-settings-changed = Changed.
cli-update-off = Update check is off. Turn on "Check for updates" in Settings to use it.
cli-update-available = WiseMann { $latest } is available (you have { $current }): { $url }
cli-update-current = WiseMann { $current } is the newest version.
cli-update-unknown = No update information yet. Check your network access, then try again.
cli-update-failed = Couldn't check for updates: { $why }

## Language names (the same in every language)
lang-name-en = English
lang-name-vi = Tiếng Việt

# M2: collections and sources
action-collection_list-desc = List your collections with their file and passage counts and indexing progress.
action-collection_create-desc = Create an empty collection to hold folders and files.
action-collection_rename-desc = Rename a collection.
action-collection_delete-desc = Delete a collection and its index and history. Your files are never touched.
action-collection_reindex-desc = Read the folders again now. Files that failed before are retried.
action-collection_files-desc = List the files in a collection with their status (up to date, needs OCR, couldn't read) and why.
action-source_list-desc = List the folders and files added to collections.
action-source_add-desc = Add a folder (with everything inside) or a single file to a collection. It is read from then on and kept up to date.
action-source_remove-desc = Stop using a folder or file in its collection and drop its index. The file itself is not touched.
cli-no-collections = No collections yet. Create one with `wisemann collection create <name>`.
cli-no-files = No files.
cli-no-sources = No folders or files added yet.
cli-done = Done.
cli-indexing-started = Added. Reading files in the background; see progress with `wisemann collection list`.
cli-collection-line = { $name }: { $files } files, { $passages } passages{ $pending ->
    [0] { "" }
   *[other] , { $pending } still being read
}

# M3: models
action-catalog_list-desc = List the models WiseMann recommends, with size, memory needed on this Mac, and whether each one fits.
action-model_list-desc = List downloaded and downloading models with their status and progress.
action-model_download-desc = Download a recommended model (resumes if interrupted, verified by checksum). Needs network access to be allowed.
action-model_pause-desc = Pause a download. Run download again to continue where it stopped.
action-model_remove-desc = Delete a downloaded model from this Mac, or cancel its download.
cli-no-models = No models downloaded yet. See `wisemann model catalog`.
cli-download-started = Downloading in the background; watch it with `wisemann model list`.

# M4: asking
action-ask-desc = Ask a question about a collection. The answer cites the passages it rests on; if your documents don't answer it, you get "not found", never a guess.
action-thread_list-desc = List past questions (threads), or search them by what was asked or answered.
action-document_view-desc = Where a cited passage is in its file (page, section) and the passage text. Use the passage id from an answer's sources.
cli-document-page = page { $page }
cli-recognised = recognised from a scan
cli-document-missing = The file is no longer where it was indexed.
action-thread_get-desc = Show one thread: every question, answer and its cited sources.
action-thread_delete-desc = Delete a thread from the history.
cli-not-found = Not found in your documents.
cli-sources = Sources
cli-no-threads = No questions yet.
cli-removed-sentences = { $count ->
    [one] 1 sentence was left out because no source supported it.
   *[other] { $count } sentences were left out because no source supported them.
}

## Ask screen (M5)
ask-empty-title = Ask your first question
ask-empty-body = Type a question below. Every answer shows exactly where it came from.
ask-error-generic = Something went wrong, so there is no answer. Try again.
ask-sources-empty = Sources for an answer appear here.
source-file-changed = This file changed after the answer was written.
nav-new-question = New question

## Models screen
nav-models = AI models
models-subtitle = Everything runs on this computer.
models-recommended = Recommended
models-installed = Installed
fit-slow = Slow on this Mac
fit-wont = Needs more memory
model-paused = Paused
model-failed = Download failed
model-pause = Pause
models-memory = Needs about { $gb } GB of memory
models-rerank = Reranker
models-available = Available for this computer
models-col-model = Model
models-col-role = Role
models-col-size = Size
models-col-speed = Speed here
models-col-status = Status
models-col-actions = Actions
role-answer = Answer
role-search = Search helper
role-rerank = Reranker
status-ready = Ready
models-stat-memory = Memory
models-stat-accel = Acceleration
models-stat-context = Context
models-stat-disk = Free disk space
models-context-value = { $k }k tokens
models-gb-total = { $gb } GB
nav-app = App

## Sidebar footer
sb-model = Model
sb-none = None loaded
sb-indexed = Indexed
sb-files = { $n ->
    [one] 1 file
   *[other] { $n } files
}

## Collection screen
col-back = Back to questions
col-meta = { $files ->
    [one] 1 file
   *[other] { $files } files
} · { $passages ->
    [one] 1 passage
   *[other] { $passages } passages
}
col-more = More
col-reindex = Re-index all
col-add = Add folder or files
col-add-folder = Folder
col-add-files = Files
col-tab-sources = Sources
col-tab-files = Files
col-indexing = { $n ->
    [one] Indexing 1 changed file
   *[other] Indexing { $n } changed files
}
col-progress = { $done } of { $total } files
col-location = Location
col-files = Files
col-watching = Watching
col-status = Status
col-folder = Folder, includes subfolders
col-folder-flat = Folder
col-single = Single file
col-on = On
col-off = Off
col-updating = Updating
col-uptodate = Up to date
col-needs-ocr = { $n ->
    [one] 1 file needs OCR
   *[other] { $n } files need OCR
}
col-remove-source = Remove
col-no-sources = No folders yet. Add a folder or files to start.
col-err-title = { $n ->
    [one] 1 file couldn't be read
   *[other] { $n } files couldn't be read
}
col-err-body = { $m ->
    [one] The other file is indexed and answers questions as usual.
   *[other] The other { $m } files are indexed and answer questions as usual.
}
col-file = File
col-problem = Problem
col-fix = What to do
col-p-encrypted = Password protected
col-f-encrypted = Save an unprotected copy in the folder.
col-p-locked = Open in another app
col-f-locked = WiseMann retries when the other app closes it.
col-p-unsupported = File type not supported
col-f-unsupported = Export it as PDF or Word.
col-p-ocr = Needs OCR
col-f-ocr = The text in this scan could not be recognised.
col-p-failed = Couldn't be read
col-f-failed = Try re-indexing the collection.
col-del-menu = Delete collection…
col-del-title = Delete { $name }?
col-del-body = Your files stay where they are; only the index and saved answers are removed. You can add the folders again later.
col-del-btn = Delete collection
col-new-title = New collection
col-new-name = Name
col-create = Create
col-create-error = Couldn't create the collection. Check that the name isn't already used.
col-add-error = Couldn't add that. Check that the folder or file still exists.
col-manage = Manage

## History screen
hist-search = Search questions
hist-today = Today
hist-yesterday = Yesterday
hist-lastweek = Last week
hist-earlier = Earlier
hist-not-found = Not found
hist-empty-title = No questions yet
hist-empty-body = Your past questions and answers appear here.
hist-no-match = Nothing matches that search.

## Settings screen
set-title = Settings
set-sn-general = General
set-sn-privacy = Privacy
set-sn-agents = Agents & CLI
set-sn-about = About
set-theme = Theme
set-theme-d = System follows your computer's setting.
set-lang-d = Answers follow the language of your question.
set-data = Data folder
set-strict = Answer only with citations
set-strict-d = Say not found instead of guessing. Applies to new collections.
set-net = Allow network access
set-net-d = For model downloads, and for update checks if you turn them on.
set-update = Check for updates
set-update-d = Once a day at most, WiseMann asks GitHub for the newest version number. It sends nothing about you and never installs anything. Needs network access.
update-available = WiseMann { $v } is available
update-open = See what's new
update-brew = If you installed with Homebrew, run brew upgrade.
update-ok = WiseMann { $v } is the newest version.
update-failed = Couldn't check for updates: { $why }
set-api = AI assistants and command line
set-api-d = Choose which other apps may use WiseMann, and what they may do.
set-api-btn = Manage
set-about-ver = Version { $v }
set-about-body = Free and open source under Apache-2.0. Part of CraftMann: well-made tools for people who make things.
set-about-oss = Includes llama.cpp (MIT), LanceDB (Apache-2.0), Nunito, Nunito Sans and JetBrains Mono (OFL-1.1).
ag-master = Let other AI apps and the command line use WiseMann
ag-master-d = Approved apps can ask your collections, the same way you do. Everything stays on this computer, and you decide what each app may do.
ag-st-on = Ready
ag-st-on-d = { $n -> 
    [one] 1 app approved
   *[other] { $n } apps approved
} · only reachable from this Mac
ag-st-off = Off
ag-st-off-d = No other app can reach WiseMann.
ag-off-tip = Turn this on to ask your collections from AI assistants such as Claude Desktop, or from Terminal with the wisemann command. You approve each app first.
ag-connect = Connect an app
ag-c-ai = AI assistants
ag-c-ai-d = Claude Desktop, Cursor and other apps. Paste this into the app's settings (some apps call it an MCP server).
ag-c-cli = Command line
ag-c-cli-d = Ask from Terminal or a script with the wisemann command.
ag-copy = Copy
ag-copied = Copied
ag-approved = Apps
ag-th-app = App
ag-th-may = What it may do
ag-th-last = Last used
ag-may-ask = Ask questions
ag-may-read = Ask questions, read passages
ag-waiting = Waiting for your approval
ag-approve = Approve
ag-remove = Remove
ag-never = Never
ag-approved-n = A new app asks you the first time it connects.
ag-read-label = Allow reading passages
ag-activity = Recent activity
ag-clear = Clear activity
ag-th-time = Time
ag-th-action = Action
ag-th-result = Result
ag-act-note = Activity records what happened, never text from your documents. Kept for 30 days.
ag-act-empty = Nothing yet.

## Agent confirmation (FR-AGT-07)
confirm-title = { $client } asks to use WiseMann
confirm-what = If you allow it, WiseMann will:
confirm-privacy-title = This text leaves WiseMann
confirm-privacy = { $client } will get the passage text. If it uses an online AI service, the text may leave your computer.
confirm-no = Don't allow
confirm-always = Always allow
confirm-once = Allow once
confirm-foot = You can change this any time in Settings › Agents & CLI.

## First run: Welcome, Models, First collection (FR-ONB-01..07)
wel-by = by
wel-by-tag = Well-made tools for people who make things
wel-title = Hi! Ask your documents anything
wel-body = WiseMann reads the files you choose and answers your questions in plain words, showing exactly where each answer came from.
wel-p1 = Stays on this computer
wel-p1d = No account, no upload, no telemetry.
wel-p2 = Every answer cited
wel-p2d = Click a citation to see the exact passage.
wel-p3 = Works offline
wel-p3d = After one model download, no internet needed.
wel-start = Get started
wel-foot = Free and open source · Apache-2.0 · No account needed
onb-st1 = Welcome
onb-st2 = Models
onb-st3 = First collection
onb-steps = Setup steps
onb-title = Choose an AI model for this computer
onb-body = We checked your computer and picked the best fit. It downloads once; after that WiseMann works without internet.
onb-hw = Detected hardware
onb-chip = Chip
onb-answer-model = AI model for answers
onb-search-desc = bge-m3 · helps find the right passages in English and Vietnamese
onb-total = Total { $gb } GB
onb-back = Back
onb-dl = Download and continue
onb-coll-title = Add your first documents
onb-coll-body = Pick a folder. WiseMann reads it on this computer and keeps it up to date. Nothing is uploaded.
onb-coll-name = Collection name
onb-coll-default = My documents
onb-coll-choose = Choose a folder
onb-coll-skip = Skip for now
onb-coll-finish = Start asking
onb-coll-chosen = Folder: { $path }
onb-dl-progress = Downloading models: { $percent }%
onb-dl-done = Models are ready.

## Models: one list
model-use = Use this model
model-in-use = In use
model-resume = Resume
model-retry = Try again

## Streaming and stopped answers (FR-ASK-02)
ask-checking = Checking every sentence against your documents…
ask-finding = Finding sources…
ask-stopped = Stopped
ask-stopped-empty = Stopped before an answer was ready.

## Right panel: Sources and History tabs
panel-aria = Sources and history
panel-glance = At a glance
glance-files = Files
glance-passages = Passages
glance-types = Types
glance-updated = Updated
glance-manage = Manage collection
ago-now = Just now
ago-min = { $n } min ago
ago-hour = { $n } h ago
ago-day = { $n } d ago
hist-filter-label = Filter this collection's history
hist-filter-ph = Filter questions
hist-all = See all history
hist-today-at = Today, { $time }
hist-sources-n = { $n ->
    [one] 1 source
   *[other] { $n } sources
}
hist-none = No questions in this collection yet.

## Compare (action description, FR-CMP)
action-compare-desc = Compare the passages an answer cited side by side: a one-line summary, an aspect table, and any text a later document removes. Every cell is checked against its passage. Needs an answer that cites at least two passages.
cli-compare-superseded = replaced by

## Compare screen (FR-CMP-01/02)
cmp-back = Back to answer
cmp-title-default = Comparison
cmp-export = Export comparison
cmp-copied = Copied
cmp-loading = Comparing the cited passages…
cmp-error = Couldn't compare these passages. Try again.
cmp-aspect = Aspect
cmp-none = Not mentioned
cmp-superseded = Removed or replaced by [{ $n }]
cmp-dropped = { $n ->
    [one] 1 statement couldn't be checked against its passage and was left out.
   *[other] { $n } statements couldn't be checked against their passages and were left out.
}

## Quick ask: the small window opened with the global shortcut (FR-SET-03)
qk-window = WiseMann quick ask
qk-switch = Collection: { $name }. Change collection
qk-close = Close (Esc)
qk-hint-open = to open,
qk-hint-close = to close
qk-answer = Answer
qk-sources = Sources
qk-show-all = Show all { $n }
qk-empty-title = Ask anything about { $collection }
qk-tip = Ask in your own words, like you would ask a colleague. Every answer shows where it came from.
qk-try = Try asking
qk-retry = Try again
qk-reword = Try different words
qk-smaller = Use smaller model
qk-no-collection = Add a collection in WiseMann first.
qk-open-main = Open WiseMann
tray-ask = Ask a question
tray-open = Open WiseMann
tray-quit = Quit WiseMann

## Settings: system
set-login = Open at login
set-login-d = Keeps folders watched in the background.
set-tray = Show in menu bar
set-tray-d = Ask from anywhere with ⌥ Space.

action-data_wipe-desc = Delete every collection's index, every saved question and answer, and the search vectors. Your documents and downloaded models stay. Only the app can do this.
set-wipe = Delete all indexes and history
set-wipe-d = Your documents and downloaded models stay.
set-wipe-btn = Delete everything
set-wipe-title = Delete all indexes and history?
set-wipe-body = Every collection's index and every saved question and answer are removed. Your documents and downloaded models stay. This can't be undone.

## Keyboard shortcuts (FR-SET-05)
set-sn-shortcuts = Keyboard shortcuts
sc-action = Action
sc-keys = Shortcut
sc-new = Ask a new question
sc-search = Search history
sc-switch = Switch collection
sc-next-cite = Next citation
sc-open-cite = Open cited passage
sc-sidebar = Toggle sidebar
sc-anywhere = Ask from anywhere
sc-settings = Settings

## Open at this passage (FR-ASK-06)
ask-open-at = Open at this passage

## Export an answer (FR-ASK-11)
ask-saved = Saved

## Ask filters (FR-ASK-07)
ask-date-week = Past 7 days
ask-date-month = Past 30 days
ask-date-year = Past year
ask-filter-menu = Filter by file type
ask-filter-date-menu = Filter by date

## Error actions (FR-ASK-10)
error-retry = Try again
error-smaller = Use smaller model
error-go-models = Go to AI models

## Drag and drop (FR-COL-02)
drop-hint = Drop to add to { $collection }
drop-hint-sub = Folders are added with everything inside. Your files stay where they are.
drop-no-collection = Create a collection first, then drop folders here.

action-collection_strict-desc = Turn "answer only with citations" on or off for one collection. On: a sentence no passage supports is removed, and an answer with nothing left is "not found". Off: uncited sentences stay but are marked.
ask-strict-off = Strict citations: off
col-strict = Answer only with citations
col-strict-d = Say not found instead of guessing.
col-rename = Rename…
col-rename-title = Rename collection
col-rename-btn = Rename
col-rename-error = Couldn't rename. Check that the name isn't empty or already used.

## Thinking card (design: Thinking states)
think-warm = Waking up the AI model
think-warm-d = The first question takes a little longer.
think-search = Searching your documents
think-search-d = Looking through { $n ->
    [one] 1 document
   *[other] { $n } documents
}
think-read = Reading { $k ->
    [one] 1 passage
   *[other] { $k } passages
}
think-read-d = From { $n ->
    [one] 1 document
   *[other] { $n } documents
}
think-read-sr = Reading the passages
think-writing = Writing…
think-slow = Still working. Long documents take a moment.
think-slow-link = Use a smaller model for faster answers
think-elapsed = { $s } s
think-stop-aria = Stop (Esc)
think-s1 = Search
think-s2 = Read
think-s3 = Write

ask-caption = Collection
ask-reword = Try different words

set-about-licences = Open source licences
set-about-feedback = Send feedback

view-aria = Document viewer
view-loading = Opening the file…
view-marked = The cited passage is marked on this page.
view-not-marked = This page is shown, but the passage could not be marked.
view-picture = This page is a picture, so the passage cannot be marked yet.
view-page = Page { $page } of { $pages }
view-prev = Previous page
view-next = Next page
view-zoom-in = Zoom in
view-zoom-out = Zoom out
view-close = Close the viewer
view-open-default = Open in default app
view-error-missing = The file is no longer where it was indexed.
view-error-large = This file is too large to show here. Open it in the default app.
view-error = The file could not be shown. Open it in the default app.
