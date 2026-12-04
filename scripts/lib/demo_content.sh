# shellcheck shell=bash disable=SC2154 # MEDIA and the other globals come from common.sh
# What the demo publishers write: publisher files, listings, READMEs, previews and pictures.
# Source it; do not run it. Every function takes the target directory first.
#
# The people, companies, domains and repositories here are invented for the demo. Domains
# use the reserved `.example` top-level domain, and the GitHub ids are made up.

# --- publishers -------------------------------------------------------------------------

publisher_zaun() { # FILE KEY_ID ADDED
  cat >"$1" <<EOF
name = "Zaun"
url = "https://github.com/zaunchat"
description = "Bots made and maintained by the Zaun project, as working examples of the bot SDK."

[[maintainers]]
login = "zaun-release-team"
github_id = 140000001

[[namespaces]]
name = "org.zaun.examples"

[[keys]]
id = "$2"
added = "$3"
status = "active"
EOF
}

publisher_mira() { # FILE KEY_ID ADDED
  cat >"$1" <<EOF
name = "Mira Okafor"
url = "https://github.com/mira-okafor"
description = "Small, dependable utility bots for study groups and hobby servers."

[[maintainers]]
login = "mira-okafor"
github_id = 4100231

[[namespaces]]
name = "io.github.mira-okafor"
github_id = 4100231

[[keys]]
id = "$2"
added = "$3"
status = "active"
EOF
}

publisher_harbor() { # FILE KEY_ID ADDED
  cat >"$1" <<EOF
name = "Harbor Labs"
url = "https://harborlabs.example"
description = "A two-person studio building moderation and onboarding tools for community teams."

[[maintainers]]
login = "tomas-lindqvist"
github_id = 5200417

[[maintainers]]
login = "ada-reyes"
github_id = 5200988

# Proved by https://harborlabs.example/.well-known/zaun-publisher.txt listing the key id.
[[namespaces]]
name = "example.harborlabs"

[[keys]]
id = "$2"
added = "$3"
status = "active"
EOF
}

# --- official: Music --------------------------------------------------------------------

bot_music() { # BOT_DIR
  local d="$1"
  mkdir -p "$d/previews"
  cat >"$d/listing.toml" <<'EOF'
publisher = "zaun"
summary = "Plays songs in voice channels, with a shared queue and pause, skip and stop buttons."
categories = ["music", "fun"]
tags = ["music", "voice", "queue", "radio"]
license = "MIT OR Apache-2.0"
icon = "icon.png"
previews = ["previews/play.json"]

[source]
repo = "https://github.com/zaunchat/zaun-bot"

[links]
docs = "https://github.com/zaunchat/zaun-bot/tree/main/examples/rust/music"
support = "https://github.com/zaunchat/zaun-bot/issues"

[[commands]]
name = "join"
description = "Join a voice channel."

[[commands.options]]
name = "channel"
description = "The voice channel to join."
required = true

[[commands]]
name = "play"
description = "Play a song now, or add it to the queue if something is playing."

[[commands.options]]
name = "song"
description = "A song to search for, or an Ogg Opus URL."
required = true

[[commands.options]]
name = "title"
description = "What to call it in the queue."

[[commands]]
name = "queue"
description = "Show what is playing and what comes next."

[[commands]]
name = "skip"
description = "Skip the current track."

[[commands]]
name = "leave"
description = "Leave the voice channel."

[why]
voice = "To join your voice channel and play audio in it."
network = "Streams audio from music.example.org, the music source the bot is set up with."
CONNECT = "To join the voice channel you pick."
SPEAK = "To play audio once it has joined."
SEND_MESSAGES = "To answer commands and show the queue with its buttons."
EOF
  cat >"$d/README.md" <<'EOF'
# Music

Music plays songs in a voice channel and keeps one shared queue for everyone in it.

## Commands

| Command | What it does |
|---|---|
| `/join channel` | Joins a voice channel. |
| `/play song [title]` | Plays a song now, or queues it when something is already playing. |
| `/queue` | Shows the current track and what comes next. |
| `/skip` | Skips to the next track. |
| `/leave` | Leaves the voice channel. |

Every answer carries **Pause**, **Resume**, **Skip** and **Stop** buttons, so you rarely
need to type a second command.

## What it asks for

- **Voice**: to join the channel and play audio.
- **Internet access to `music.example.org`**: the only place it streams audio from.
- **Send messages**: to answer commands.

It does not read your messages and keeps no data after it leaves the channel.

This bot is a working example of the Zaun bot SDK. Its source is in the
[zaun-bot repository](https://github.com/zaunchat/zaun-bot/tree/main/examples/rust/music).
EOF
  cat >"$d/previews/play.json" <<'EOF'
{
  "spec": 1,
  "title": "Play a song and skip it",
  "steps": [
    { "kind": "invoke", "command": "play", "options": [ { "name": "song", "value": "Clair de lune" } ] },
    {
      "kind": "bot_message",
      "message": {
        "content": "Playing **Clair de lune**",
        "components": [
          { "type": 1, "components": [
            { "type": 2, "style": 2, "label": "Pause", "emoji": "⏸", "custom_id": "music:pause" },
            { "type": 2, "style": 2, "label": "Skip", "emoji": "⏭", "custom_id": "music:skip" },
            { "type": 2, "style": 4, "label": "Stop", "emoji": "⏹", "custom_id": "music:stop" }
          ] }
        ]
      }
    },
    { "kind": "invoke", "command": "play", "options": [ { "name": "song", "value": "Gymnopédie No. 1" } ] },
    { "kind": "bot_message", "message": { "content": "Queued **Gymnopédie No. 1** (#1)" } },
    { "kind": "invoke", "command": "queue" },
    {
      "kind": "bot_message",
      "message": {
        "content": "Now playing: **Clair de lune** (1:12 of 5:03)\nUp next:\n1. Gymnopédie No. 1",
        "components": [
          { "type": 1, "components": [
            { "type": 2, "style": 2, "label": "Pause", "emoji": "⏸", "custom_id": "music:pause" },
            { "type": 2, "style": 2, "label": "Skip", "emoji": "⏭", "custom_id": "music:skip" },
            { "type": 2, "style": 4, "label": "Stop", "emoji": "⏹", "custom_id": "music:stop" }
          ] }
        ]
      }
    },
    { "kind": "click", "custom_id": "music:skip" },
    { "kind": "bot_message", "replace": true, "message": { "content": "Now playing: **Gymnopédie No. 1** (0:00 of 3:05)\nThe queue is empty." } }
  ]
}
EOF
  "${MEDIA[@]}" icon "$d/icon.png" music c05621 9b2c2c
}

# --- community: Pingback (Mira Okafor) --------------------------------------------------

bot_pingback() {
  local d="$1"
  mkdir -p "$d/previews"
  cat >"$d/listing.toml" <<'EOF'
publisher = "mira"
summary = "Answers /ping so you can check at a glance that your bot host is up and responding."
categories = ["utility", "developer"]
tags = ["ping", "uptime", "status"]
license = "MIT OR Apache-2.0"
icon = "icon.png"
previews = ["previews/ping.json"]

[source]
repo = "https://github.com/mira-okafor/pingback"

[links]
homepage = "https://github.com/mira-okafor/pingback"
docs = "https://github.com/mira-okafor/pingback#readme"
support = "https://github.com/mira-okafor/pingback/issues"

[[commands]]
name = "ping"
description = "Check that the bot is alive."

[why]
VIEW_CHANNEL = "To see the channel where you ran /ping."
SEND_MESSAGES = "To answer /ping in that channel."
EOF
  cat >"$d/README.md" <<'EOF'
# Pingback

Pingback answers `/ping` with `pong 🏓`. That is all it does, on purpose: when you run a
bot host for a study group or a hobby server, it is the quickest way to see that the host
is up, connected and answering commands.

## Commands

- `/ping`: the bot answers `pong 🏓` in the same channel.

## What it asks for

- **View channel** and **Send messages**, to answer in the channel where you ran the
  command. Nothing else: no message content, no network, no storage.

## Privacy

Pingback keeps no data at all. It sees only the `/ping` commands you send it.

Questions and bug reports are welcome in the
[issue tracker](https://github.com/mira-okafor/pingback/issues).
EOF
  cat >"$d/previews/ping.json" <<'EOF'
{
  "spec": 1,
  "title": "Check that the host is up",
  "steps": [
    { "kind": "invoke", "command": "ping" },
    { "kind": "bot_message", "message": { "content": "pong 🏓" } },
    { "kind": "user_message", "content": "Great, the host is back after the restart." }
  ]
}
EOF
  "${MEDIA[@]}" icon "$d/icon.png" ping 2b6cb0 2c7a7b
}

# --- community: Quick Poll (Mira Okafor) ------------------------------------------------

bot_quickpoll() {
  local d="$1"
  mkdir -p "$d/previews" "$d/screenshots"
  cat >"$d/listing.toml" <<'EOF'
publisher = "mira"
summary = "Yes/no polls with live vote counts and one-click voting buttons."
categories = ["productivity", "community"]
tags = ["poll", "vote", "survey", "meetings"]
license = "MIT"
icon = "icon.png"
previews = ["previews/poll.json"]

[source]
repo = "https://github.com/mira-okafor/quickpoll"

[links]
docs = "https://github.com/mira-okafor/quickpoll#readme"
support = "https://github.com/mira-okafor/quickpoll/issues"

[[screenshots]]
path = "screenshots/poll.png"
alt = "A channel where Quick Poll asked whether to move the weekly sync to Thursday, with the running totals below."

[[commands]]
name = "poll"
description = "Start a yes/no poll."

[[commands.options]]
name = "question"
description = "What to ask, up to 80 characters."
required = true

[why]
VIEW_CHANNEL = "To see the channel where you start a poll."
SEND_MESSAGES = "To post the poll."
EMBED_LINKS = "To show the question and the running totals as a card."
EOF
  cat >"$d/README.md" <<'EOF'
# Quick Poll

Ask a yes/no question and let people vote with one click. The card updates as votes come
in, and each person has one vote: clicking the other button moves it.

![A poll in a channel](screenshots/poll.png)

## Commands

- `/poll question`: posts the question with **Yes** and **No** buttons.

## Good to know

- Votes are kept only while the bot runs. Restarting the bot starts every open poll from
  zero.
- Anyone who can see the channel can vote.

## What it asks for

- **View channel** and **Send messages**, to post the poll.
- **Embed links**, to show the question and totals as a card.

Made by Mira Okafor. Source and issues on
[GitHub](https://github.com/mira-okafor/quickpoll).
EOF
  cat >"$d/previews/poll.json" <<'EOF'
{
  "spec": 1,
  "title": "Vote on moving a meeting",
  "steps": [
    { "kind": "invoke", "command": "poll", "options": [ { "name": "question", "value": "Move the weekly sync to Thursday?" } ] },
    {
      "kind": "bot_message",
      "message": {
        "embeds": [ { "title": "Move the weekly sync to Thursday?", "color": 3066993, "fields": [
          { "name": "Yes", "value": "0", "inline": true },
          { "name": "No", "value": "0", "inline": true }
        ] } ],
        "components": [
          { "type": 1, "components": [
            { "type": 2, "style": 3, "label": "Yes", "emoji": "👍", "custom_id": "yes:Move the weekly sync to Thursday?" },
            { "type": 2, "style": 4, "label": "No", "emoji": "👎", "custom_id": "no:Move the weekly sync to Thursday?" }
          ] }
        ]
      }
    },
    { "kind": "click", "custom_id": "yes:Move the weekly sync to Thursday?" },
    {
      "kind": "bot_message",
      "replace": true,
      "message": {
        "embeds": [ { "title": "Move the weekly sync to Thursday?", "color": 3066993, "fields": [
          { "name": "Yes", "value": "1", "inline": true },
          { "name": "No", "value": "0", "inline": true }
        ] } ],
        "components": [
          { "type": 1, "components": [
            { "type": 2, "style": 3, "label": "Yes", "emoji": "👍", "custom_id": "yes:Move the weekly sync to Thursday?" },
            { "type": 2, "style": 4, "label": "No", "emoji": "👎", "custom_id": "no:Move the weekly sync to Thursday?" }
          ] }
        ]
      }
    }
  ]
}
EOF
  "${MEDIA[@]}" icon "$d/icon.png" poll 2f855a 276749
  "${MEDIA[@]}" screenshot "$d/screenshots/poll.png" 2f855a 5
}

# --- community: Feedback Desk (Harbor Labs) ---------------------------------------------

bot_feedback() {
  local d="$1"
  mkdir -p "$d/previews" "$d/screenshots"
  cat >"$d/listing.toml" <<'EOF'
publisher = "harbor-labs"
summary = "A /feedback form that collects suggestions privately and posts them as tidy cards for your moderators."
categories = ["moderation", "community"]
tags = ["feedback", "forms", "suggestions", "modals"]
license = "Apache-2.0"
icon = "icon.png"
previews = ["previews/feedback.json"]

[source]
repo = "https://github.com/harbor-labs/feedback-desk"

[links]
homepage = "https://harborlabs.example/feedback-desk"
docs = "https://harborlabs.example/docs/feedback-desk"
support = "https://github.com/harbor-labs/feedback-desk/issues"

[[screenshots]]
path = "screenshots/card.png"
alt = "A feedback card in the moderators' channel, with the subject, the message and who sent it."

[[commands]]
name = "feedback"
description = "Open the feedback form."

[why]
VIEW_CHANNEL = "To see the channel where the form was opened."
SEND_MESSAGES = "To confirm each submission and post it as a card."
EMBED_LINKS = "To format each submission as a card with its subject and sender."
EOF
  cat >"$d/README.md" <<'EOF'
# Feedback Desk

Feedback Desk gives your members a calm way to send suggestions and concerns. `/feedback`
opens a short form; the sender gets a private thank-you, and the submission is posted as a
card your moderators can discuss.

![A feedback card](screenshots/card.png)

## Commands

- `/feedback`: opens the form, with a subject and a message of 10 to 2000 characters.

## What it asks for

- **View channel**, **Send messages** and **Embed links**, to confirm submissions and post
  them as cards.

## Support

Harbor Labs answers issues on [GitHub](https://github.com/harbor-labs/feedback-desk/issues),
usually within two working days. Documentation lives at
[harborlabs.example](https://harborlabs.example/docs/feedback-desk).
EOF
  cat >"$d/previews/feedback.json" <<'EOF'
{
  "spec": 1,
  "title": "Send a suggestion",
  "steps": [
    { "kind": "invoke", "command": "feedback" },
    {
      "kind": "modal",
      "modal": {
        "custom_id": "feedback",
        "title": "Feedback",
        "components": [
          { "type": 18, "label": "Subject", "component": { "type": 4, "custom_id": "subject", "style": 1, "min_length": 1, "max_length": 80 } },
          { "type": 18, "label": "What should we know?", "component": { "type": 4, "custom_id": "body", "style": 2, "min_length": 10, "max_length": 2000, "placeholder": "Be specific" } }
        ]
      }
    },
    { "kind": "submit", "values": [
      { "custom_id": "subject", "value": "Quiet hours for the music channel" },
      { "custom_id": "body", "value": "Could we pause the music bot after 23:00? Several of us study late and the voice channel is the only one with the study timer." }
    ] },
    { "kind": "bot_message", "message": { "content": "Thanks — your feedback was posted.", "flags": 64 } },
    {
      "kind": "bot_message",
      "message": {
        "embeds": [ {
          "title": "Feedback: Quiet hours for the music channel",
          "description": "Could we pause the music bot after 23:00? Several of us study late and the voice channel is the only one with the study timer.",
          "color": 3447003,
          "footer": { "text": "from Lena" }
        } ]
      }
    }
  ]
}
EOF
  "${MEDIA[@]}" icon "$d/icon.png" feedback 3182ce 553c9a
  "${MEDIA[@]}" screenshot "$d/screenshots/card.png" 3182ce 3
}

# The listing change that comes with Feedback Desk 1.1.0: say why it now reaches the network.
bot_feedback_v11() {
  cat >>"$1/listing.toml" <<'EOF'
network = "Forwards each submission to your team's relay at relay.harborlabs.example, so it also reaches your help desk."
EOF
  cat >>"$1/README.md" <<'EOF'

## New in 1.1.0

- **Forwarding**: each submission can also go to your help desk through
  `relay.harborlabs.example`. This is the only host the bot contacts, and it is off until
  you set a relay token in the bot's settings.
- **Anonymous cards**: moderators can hide the sender's name on posted cards.
EOF
}

# --- community: Harbor Welcome (Harbor Labs) --------------------------------------------

bot_welcome() {
  local d="$1"
  mkdir -p "$d"
  cat >"$d/listing.toml" <<'EOF'
publisher = "harbor-labs"
summary = "Greets new members by direct message with your server's rules and answers their first questions."
categories = ["community", "moderation"]
tags = ["welcome", "onboarding", "dm", "rules"]
license = "Apache-2.0"
icon = "icon.png"

[source]
repo = "https://github.com/harbor-labs/harbor-welcome"

[links]
homepage = "https://harborlabs.example/welcome"
support = "https://github.com/harbor-labs/harbor-welcome/issues"

[[commands]]
name = "dm-me"
description = "Get the welcome message again by direct message."

[why]
members = "To notice when someone joins, so it can greet them."
dms = "To send the welcome message and read the replies to it."
VIEW_CHANNEL = "To answer when someone mentions it in a channel."
SEND_MESSAGES = "To send the welcome message and its answers."
EOF
  cat >"$d/README.md" <<'EOF'
# Harbor Welcome

Harbor Welcome sends every new member a short, friendly direct message. Members can reply
`rules` to get the rules again, and anyone can run `/dm-me` to get the message later.

## What it asks for

- **Members**: to notice when someone joins.
- **Direct messages**: to send the welcome and read replies to it. It reads only messages
  sent to it, and mentions of it.
- **View channel** and **Send messages**: to answer mentions and commands.

It stores nothing: no member list, no message history.

Made by Harbor Labs. Issues and ideas go to
[GitHub](https://github.com/harbor-labs/harbor-welcome/issues).
EOF
  "${MEDIA[@]}" icon "$d/icon.png" welcome dd6b20 c53030
}

# --- registry-maintainer files ----------------------------------------------------------

collection_starters() { # FILE
  cat >"$1" <<'EOF'
title = "Starter kit for new servers"
description = "Small, well-behaved bots that cover the basics: a health check, quick decisions, feedback and a warm welcome."
bots = ["example.harborlabs.welcome", "io.github.mira-okafor.pingback", "io.github.mira-okafor.quickpoll", "example.harborlabs.feedback"]
EOF
}

advisory_feedback() { # FILE DATE
  cat >"$1" <<EOF
id = "ZBA-2026-0001"
published = "$2"
severity = "low"
summary = "Feedback Desk before 1.1.0 posts the sender's display name on every card."
details = "Cards posted by versions before 1.1.0 always show who sent the feedback. Version 1.1.0 lets moderators turn this off for anonymous suggestions. Update to 1.1.0 if your members expect anonymity."
references = ["https://github.com/harbor-labs/feedback-desk/issues/14"]

[[affected]]
app_id = "example.harborlabs.feedback"
fixed = "1.1.0"
EOF
}
