# The screen's text in English. The Japanese text is in ../ja/main.ftl under the same keys (tests/locales.rs checks that
# both files have the same keys and variables). The screen fills in the arguments ({ $name }). The server also reads this file for the report (/paper). Keys starting with
# upstream-, params-, period- and the keys session-unknown, internal-error and load-unset are written by the server in its answers.

# The header
version = Version { $version }

# Views (the top bar)
view-dashboard = Overview
view-paper = Report
view-observatory = Load comparison

# Load comparison (/observatory)
obs-about = Load comparison chart (cost, tokens, load and { $sessions } sessions)
obs-grain = Cost and tokens per { $bin }, load every { $step } (aligned on UTC boundaries)
grain-seconds = { $n } s
grain-minutes = { $n } min
grain-hours = { $n } h
obs-cost = Cost (per hour)
obs-tokens = Tokens (per minute)
obs-load = Load (1 min)
obs-load-source = Host load from Prometheus (node_load1)
obs-load-top = max { $load }
obs-load-empty = No load points in this period
obs-load-failed = Cannot read the load ({ $why })
obs-sessions = Sessions (first row to last row)
obs-more = Largest cost only; { $n } more sessions
obs-rate-cost = { $cost }/h
obs-rate-tokens = { $tokens }/min
obs-at = Around { $time }
obs-overlap = Sessions with rows in this bucket
obs-overlap-none = No session has rows in this bucket
obs-hint = Move across the chart; every row points at the same time
load-unset = No Prometheus address is set (TOKEN_USAGE_VIEW_PROMETHEUS_URL)

# The filter row (period and project)
filter-period = Period
filter-project = Project
project-all = All
period-24h = 24 hours
period-7d = 7 days
period-30d = 30 days
period-chosen = chosen period
period-custom = { $from } – { $to }
back = ← Back to the overview

# Notes on what was read
loading = Loading
reload = Reload
as-of = Rows up to { $time } (when castlist started reading)
cut-rows = Too many rows; stopped after { $read } rows (numbers are low)
cut-time = Could not read all rows in time; stopped after { $read } rows (numbers are low)
previous-cut = The previous period was only partly read (the change is too large)

# Cards
card-cost = Cost ({ $period })
card-tokens = Tokens
card-cache = Cache read share
card-cache-tokens = { $tokens } tokens
card-sessions = Sessions · requests
card-per-request = { $cost } per request
change = { $change } from the previous period
change-points = { $change } pt from before
change-none = The previous period was 0
change-unread = Cannot read the previous period

# Cost over time
chart-title = Cost over time (models by shade and hatching · { $step })
step-hour = 1 hour
step-day = 1 day
chart-empty = No rows in this period
chart-peak = Peak { $cost }/{ $per }
per-hour = hour
per-day = day
model-other = Others

# Roles, subjects and sessions
roles-title = By role
subjects-title = By subject
sessions-title = By session (click for the cost breakdown)
none = (none)
more-rows = { $n } more
col-session = Session
col-subject = Subject
col-model = model · effort
col-tokens = Input / cache read / cache write / output
col-cost = Cost
token-input = Input
token-cache-read = Cache read
token-cache-write = Cache write
token-output = Output
part-cache-write-5m = Cache write (5 min)
part-cache-write-1h = Cache write (1 hour)
part-unsplit = Rows without a breakdown { $cost }
session-requests = { $requests } requests · { $cost } in all
session-open = Show only this session

# The session screen
session-title = Session { $name }
session-model = model { $model } · effort { $effort }
session-place = Project { $project } · role { $role } · subject { $subject }
cli = CLI { $cli }
session-unread = Cannot read the session's name and labels ({ $why })

# Context growth (session view)
context-title = Context growth (largest total input tokens per hour)
context-largest = Largest { $tokens } tokens · { $count } compactions
context-about = Context growth chart (largest { $tokens } tokens)
context-empty = No main API requests in this period
context-window = Auto-compact window { $tokens }
context-window-default = Auto-compact window { $tokens } (default, assumed)
context-line = Long-input threshold { $tokens } ({ $model })
context-keys = Blue line: largest total input tokens per hour (thick red where long-input requests happened) · Dashed vertical: compaction · Red line: auto-compact window · Yellow dashes: long-input threshold
context-keys-unwindowed = Blue line: largest total input tokens per hour (thick red where long-input requests happened) · Dashed vertical: compaction · Yellow dashes: long-input threshold (only Claude Code sessions have an auto-compact window)
context-compacted = Compacted { $before } → { $after } tokens
context-compacted-plain = Compacted

# Long input premium
long-title = Long input premium
long-empty = No rows for models with a premium
long-threshold = Threshold { $tokens } tokens
long-over = Over { $over } of { $requests } requests
long-extra = Extra { $extra }
long-extra-partial = Extra { $extra } or more (some rows cannot be counted)
long-extra-unknown = Extra cannot be counted (rates differ by field)
long-straddle = { $n } more in the bucket across the threshold (unknown whether over)
long-near = The peak is { $tokens } tokens below the threshold
long-terms-haiku = Over 100,000 tokens, every field costs 5×
long-terms-astra = Over 272,000 tokens, input and cache cost 2× and output 1.5×
long-banded = Older rows are counted from the recorded buckets (25,000 tokens each), so the numbers are close values
long-unknown = Models with an unknown premium: { $models }

# The report (/paper; text the server puts in its HTML)
paper-summary = { $tokens } tokens · { $sessions } sessions · { $requests } requests
paper-breakdown = Token breakdown
paper-share = { $value } ({ $share })
paper-flow-title = Cost flow: model → role → subject
paper-models-title = By model
paper-sessions-title = By session
paper-col-role = Role
paper-col-model = Model
paper-col-sessions = Sessions
paper-col-requests = Requests
paper-col-share = Share
paper-failed = Cannot show the report

# Separator for lists
list-separator = { ", " }

# Cannot reach the server (written by the screen)
server-unreachable = Cannot reach the server
server-returned = The server returned { $status }
server-unreadable = Cannot read the server's answer

# Wrong arguments (written by the server)
params-unknown = Unknown argument { $name } (accepted: { $known })
params-once = Give the argument { $name } only once
params-time = The argument { $name } is an RFC 3339 time
params-period = The argument period is one of { $known }
params-session = The argument session { $id } is not a castlist session id (a lowercase UUID)
params-window = Choose the period by period, or by both from and to (not both ways)
period-not-after = to must be after from
period-too-long = The period is at most { $days } days
session-unknown = castlist has no such session
internal-error = The server failed internally

# Cannot read the services (written by the server)
upstream-slow = no answer in time
upstream-unreachable = cannot connect
upstream-unreadable = unreadable answer
upstream-returned = returned { $status }
upstream-next-page = refused the next page ({ $detail })
upstream-rejected = { $service } refused: { $detail }
upstream-failed = Cannot ask { $service } ({ $why }). Wait a little and reload
