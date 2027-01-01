# Changelog

Notable changes to sjmb, newest first. Entries up to 1.15.5 were reconstructed from the git history. Releases are not
tagged, so each date is that of the commit that set the version in `Cargo.toml`. Consecutive releases with nothing but
dependency updates or internal cleanup are grouped together.

## Contents

- [Unreleased](#unreleased)
- 1.x: [1.16](#116) · [1.15](#115) · [1.14](#114) · [1.13](#113) · [1.12](#112) · [1.11](#111) · [1.10](#110) · [1.9](#19) ·
  [1.8](#18) · [1.7](#17) · [1.6](#16) · [1.5](#15) · [1.4](#14) · [1.3](#13) · [1.2](#12) · [1.1](#11) · [1.0](#10)
- 0.x: [0.9](#09) · [0.8](#08) · [0.7](#07) · [0.6](#06) · [0.5](#05) · [0.4](#04) · [0.3](#03) · [0.2](#02) ·
  [0.1](#01)

## Unreleased

## 1.16

### 1.16.2 - 2027-01-01

- Fixed: URL logging reports separate counts for sightings and metadata written to PostgreSQL.

### 1.16.1 - 2027-01-01

- Fixed: Instagram post and Reel previews use the page's Open Graph title when available, including in the shared
  database when metadata logging is enabled.

### 1.16.0 - 2027-01-01

- Added: set `url_log_metadata` to save link preview metadata in a shared urlharvest database and avoid a second
  fetch for those sightings. This applies to channels with URL logging and previews enabled.

## 1.15

### 1.15.9 - 2027-01-01

- Fixed: YouTube video links now show titles via YouTube's oEmbed endpoint. Existing preview settings apply.

### 1.15.8 - 2027-01-01

- Fixed: public X and Twitter post links now show the author and a post excerpt via X's oEmbed API. Existing preview
  settings apply.

### 1.15.7 - 2027-01-01

- Changed: routine dependency updates in `Cargo.lock`, including jiff 1.2.

### 1.15.6 - 2026-12-31

- Changed: routine dependency updates in `Cargo.lock`.
- Changed: sjmb can be built without git, such as from a source archive. The branch and commit are then shown as
  `unknown` in the `--debug` log. Earlier the build failed.
- Changed: replaced the unmaintained date and time libraries chrono and chrono-tz with jiff. The IRC library still uses
  chrono.
- Changed: `url_dup_timezone` follows the system's timezone data, so rule changes come with system updates. Data bundled
  in the program is used for names that the system does not have. Upper and lower case do not matter in the names.
- Fixed: the commit shown in the `--debug` log is always the one that was built. It could be an older one.

### 1.15.5 - 2026-12-04

- Added: TLS for PostgreSQL connections, using Rustls with hybrid post-quantum key exchange preferred. `sslmode` in
  `url_log_db` controls it. Without one, TLS is tried first and plaintext is the fallback.
- Changed: the example configuration sets `sslmode=disable` for its local database.

### 1.15.4 - 2026-12-02

- Fixed: HTTP/2 stream errors when fetching from some sites. Fetches now use HTTP/1.1 only.

### 1.15.3 - 2026-11-12

- Changed: successful URL log inserts are logged at info level again.

### 1.15.2 - 2026-10-17

- Changed: `--debug` and `--trace` add detail from sjmb only; dependencies stay at info level.
- Changed: queue overflow messages name the input, operation, or output queue.
- Fixed: bursts of server replies, such as when joining many channels, no longer fill the input queue. The queue now
  holds 256 events and takes only those the bot acts on.

### 1.15.1 - 2026-10-17

- Changed: IRC registration may take 60 seconds instead of 30.
- Changed: the reconnect delay resets only after the bot has been registered for a minute, not merely connected.

### 1.15.0 - 2026-10-17

- Added: optional `privileged_userhosts` masks, so that privileged commands can require a matching `user@host` as well
  as the nickname.
- Added: IRC over TLS, enabled with `use_tls = true` in `irc.toml`. Connections stay plaintext when it is not set.
- Added: nickname and channel comparison follows the server's `CASEMAPPING`.
- Security: URL fetches refuse non-public addresses and URLs with embedded credentials, also after redirects, and ignore
  proxy environment variables.
- Changed: fetches are limited to 4 KiB URLs, five redirects, 10 seconds, and 1 MiB of text. At most four URLs per
  message and four replies per URL command are handled.
- Changed: all replies, including page titles and duplicate notices, go through the throttled output queue, which also
  waits for the server to keep up.
- Changed: full queues discard new work instead of blocking, and queued work expires after three minutes.
- Changed: configuration is validated more strictly: a 1 MiB size limit, unique single-word command names, capture
  group 1 in extraction regexes, and sane expiry days.
- Changed: database outages no longer prevent startup. Queries have timeouts, and failed inserts are no longer retried.
- Fixed: connection failures are retried, with delays growing from 2 to 30 seconds, instead of ending the program.
- Fixed: the bot keeps answering server pings even when command handling is slow.
- Fixed: a reload applies changed command names, and a failed reload leaves the running settings intact.
- Fixed: a pending `+o` is dropped if the user has left or changed nick in the meantime.

## 1.14

### 1.14.0 - 2026-08-29

- Added: `version` private-message command, open to everyone. Rename it with `cmd_version`, which is optional.

## 1.13

### 1.13.0 - 2026-07-28

- Fixed: the bot recognizes its own nickname when the server accepts an alternate nick at registration.

## 1.12

### 1.12.0 - 2026-07-20

- Changed: URL logging no longer updates the `url_changed` table, so that table is not needed anymore.

## 1.11

### 1.11.3 - 2026-07-20

- Changed: URL command templates use Tera 2. The `slugify` filter from Tera 1 keeps working.

### 1.11.2 - 2026-06-14

- Fixed: a build failure caused by incompatible Brotli dependencies.

### 1.11.1 - 2026-06-12

- Documentation and dependency updates only.

### 1.11.0 - 2026-05-16

- Added: tracking of channel user modes, so that `+o` is not given to someone who already has it.
- Changed: the pause between channel operations varies randomly, from 2.5 to 3.5 seconds.

## 1.10

### 1.10.7 - 2026-05-13

- Security: HTTPS certificates are now verified when fetching URLs.
- Changed: database connections come from a shared pool instead of being opened for every URL.

### 1.10.6 - 2026-04-28

- Changed: the build fails if its version metadata cannot be collected.

### 1.10.5 - 2026-03-28

- Changed: the operation and message queues are bounded to 42 items each.

### 1.10.4 - 2026-02-04

- Changed: channel operations are sent at most every 2.5 seconds and messages every 1.5 seconds.

### 1.10.3 - 2026-01-01

- Internal refactoring and dependency updates only.

### 1.10.1, 1.10.2 - 2025-12-27, 2025-12-29

- Fixed: deadlocks introduced in 1.10.0, when handling messages and invite requests.

### 1.10.0 - 2025-12-27

- Changed: command handlers are asynchronous (internal rewrite).

## 1.9

### 1.9.1 - 2025-10-27

- Internal cleanup and dependency updates only.

### 1.9.0 - 2025-07-28

- Fixed: PostgreSQL connections that hung silently. Database TLS support was removed to achieve this; it returned in
  1.15.5.

## 1.8

### 1.8.2 - 2025-05-21

- Changed: channel operations are sent at most every 2 seconds and messages every second.

### 1.8.1 - 2025-05-07

- Dependency and build script updates only.

### 1.8.0 - 2025-02-21

- Changed: building requires Rust 2024 edition support.
- Removed: IRC over TLS. It returned in 1.15.0.

## 1.7

### 1.7.2 - 2025-01-21

- Added: IRC over TLS, CTCP replies, and character encoding support in the IRC client.

### 1.7.1 - 2025-01-21

- Dependency updates only.

### 1.7.0 - 2024-04-17

- Added: invite blacklisting by nickname.
- Changed: `invite_blacklist` is replaced by the required settings `invite_bl_userhost` and `invite_bl_nick`.

## 1.6

### 1.6.0 - 2024-04-17

- Added: invite blacklisting by `user@host`, with the required setting `invite_blacklist`.

## 1.5

### 1.5.0 - 2024-04-16

- Changed: logging uses `tracing`, so the log format is different.

## 1.4

### 1.4.0 - 2024-03-23

- Changed: URLs are logged to PostgreSQL instead of SQLite. `url_log_db` is now a connection URL. Existing SQLite data
  is not migrated.
- Removed: the `sqlite` and `irc_tls` build features, and with the latter IRC over TLS.

## 1.3

### 1.3.0 - 2024-03-21

- Added: HTTP/2 support and decoding of the declared character set when fetching URLs.

## 1.2

### 1.2.1, 1.2.2 - 2023-12-04 to 2024-03-10

- Internal refactoring and dependency updates, including the move from `structopt` to `clap` for the command line.

### 1.2.0 - 2023-11-25

- Added: Brotli, gzip, and deflate support when fetching URLs.
- Changed: URL commands accept any `text/*` response, not only HTML.

## 1.1

### 1.1.8 - 2023-11-14

- Fixed: pages with invalid UTF-8 no longer fail to load.

### 1.1.7 - 2023-11-11

- Dependency updates only.

### 1.1.6 - 2023-10-31

- Added: HTTP redirects are followed, up to three, and a response must begin within 5 seconds.

### 1.1.5 - 2023-10-31

- Fixed: titles of pages whose content type includes a character set, and requests lacking a `Host` header.

### 1.1.4 - 2023-10-31

- Changed: only HTML responses are read.

### 1.1.3 - 2023-10-31

- Internal refactoring only.

### 1.1.2 - 2023-10-30

- Added: `minsize` build profile and the `build-mips` cross-build script.
- Added: optional build features `sqlite` and `irc_tls`, both on by default. The latter restores IRC over TLS.

Version 1.1.1 was skipped.

### 1.1.0 - 2023-10-30

- Changed: OpenSSL is replaced by Rustls. This release has no IRC over TLS.

## 1.0

### 1.0.4 to 1.0.8 - 2023-06-28 to 2023-10-25

- Dependency updates only.

### 1.0.3 - 2023-06-16

- Changed: channel operations are sent at most every 3 seconds.

### 1.0.2 - 2023-05-31

- Changed: channel operations are sent at most every 2 seconds.

### 1.0.1 - 2023-05-28

- Dependency updates only.

### 1.0.0 - 2023-05-06

- Added: every private-message command can be renamed, with the required settings `cmd_dumpacl`, `cmd_join`, `cmd_nick`,
  `cmd_reload`, and `cmd_say`.
- Changed: duplicate checks run in the operation queue, and channel operations are sent at most every second.

## 0.9

### 0.9.4 to 0.9.6 - 2023-03-25 to 2023-05-04

- Dependency updates only.

### 0.9.3 - 2023-03-11

- Fixed: the bot no longer says `???` about URLs it has not seen before.

### 0.9.2 - 2023-02-26

- Added: per-channel time zones for duplicate notices, with the required setting `url_dup_timezone`.

### 0.9.1 - 2023-02-23

- Added: per-channel expiry of duplicate URLs, with the required setting `url_dup_expire_days`.

### 0.9.0 - 2023-02-19

- Added: notices about duplicate URLs, with the required setting `url_dup_complain_channels`.
- Added: `*` as the default entry in the channel settings.

## 0.8

### 0.8.1 - 2023-01-17

- Changed: the log shows who posted a URL and where.
- Fixed: the `url_changed` table is updated after each logged URL.

### 0.8.0 - 2023-01-17

- Added: URL logging to SQLite, with the required settings `url_log_channels`, `url_log_db`, and `url_blacklist`.
- Changed: titles may be 400 bytes long instead of 42.

## 0.7

### 0.7.6 - 2023-01-11

- Changed: titles are trimmed and limited to 42 bytes.

### 0.7.3 to 0.7.5 - 2022-11-06 to 2022-12-28

- Internal cleanup and dependency updates only.

### 0.7.2 - 2022-10-04

- Fixed: line breaks and repeated whitespace in titles are collapsed.

### 0.7.1 - 2022-09-21

- Internal cleanup only.

### 0.7.0 - 2022-09-21

- Added: URL rewriting, with the required settings `url_mut_list` and `url_mut_channels`.
- Added: URL commands are enabled per channel, with the required setting `url_cmd_channels`.
- Changed: `mode_o_acl` and `auto_o_acl` are lists in `sjmb.json` instead of names of separate files.

## 0.6

### 0.6.1 to 0.6.5 - 2022-08-28 to 2022-09-15

- Changed: URL titles and URL commands are fetched through the operation queue.
- Fixed: several errors that could crash the bot are now reported instead.

### 0.6.0 - 2022-08-27

- Changed: outgoing messages are throttled to one every 2 seconds. Invites, joins, and nick changes share the channel
  operation throttle.

## 0.5

### 0.5.2 - 2022-08-25

- Changed: channel mode changes are throttled to one every 5 seconds.

### 0.5.1 - 2022-08-25

- Fixed: a reload applies changed command names.

### 0.5.0 - 2022-08-24

- Added: `join` command.
- Added: `args`, the list of arguments, in URL command templates.
- Changed: `dumpacl` replaces `mode_o_acl` and shows the auto-op list too.

## 0.4

### 0.4.4 - 2022-08-14

- Changed: URL commands tolerate invalid certificates and old TLS versions.

### 0.4.3 - 2022-08-14

- Fixed: an error while handling a message no longer drops the connection.
- Fixed: other users' nick changes are not mistaken for the bot's own.

### 0.4.2 - 2022-08-04

- Added: `nick` command.
- Changed: titles are shown in quotes, without the `URL Title:` prefix.

### 0.4.0, 0.4.1 - 2022-07-01

- Added: URL commands such as `!metar`, defined with the required setting `url_cmd_list`.

## 0.3

### 0.3.1 - 2022-06-29

- Added: `say` can name the target channel, and `reload` reports its result to the requester.

### 0.3.0 - 2022-06-28

- Added: the bot reconnects 10 seconds after losing its connection.
- Changed: `privileged_nicks` replaces `owner`, allowing several privileged users.
- Changed: `url_fetch_channels` replaces `url_fetch_title`, enabling titles per channel.

## 0.2

### 0.2.1 - 2022-06-25

- Changed: URLs are normalized before fetching, and titles that only repeat the URL are not shown.

### 0.2.0 - 2022-06-25

- Added: titles of web pages linked on a channel, with the required settings `url_regex` and `url_fetch_title`.

## 0.1

### 0.1.1 - 2022-06-19

- Added: invite requests, automatic `+o` on join, and `reload` and `mode_o_acl` commands for the owner.
- Changed: `+o` requires a matching `user@host` regex. Others get `+v` instead.
- Changed: `cmd_mode_o` and `cmd_mode_v` replace `o_password` and `v_password`.

### 0.1.0 - 2022-05-03

- First version: gives `+o` and `+v` on request by private message and speaks on the channel for its owner.
