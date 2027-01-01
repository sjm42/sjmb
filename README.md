# sjmb

A reconnecting IRC bot written in Rust. It looks after channel operator status and invites, shows the titles of linked
web pages and YouTube videos as well as excerpts from public X posts, and remembers which links have been posted before.

## Features

- **Auto-op**: gives `+o` on join to users matching a regex ACL
- **Requests by private message**: invite, `+o`, `+v`, and version, for everyone or as limited by ACLs and blacklists
- **Administration by private message**: join, nick, say, ACL dump, and configuration reload, for privileged users only
- **Link previews**: shows page titles, YouTube video titles, and excerpts from public X posts linked on a channel
- **Duplicate links**: logs URLs to PostgreSQL and points out repeats within a configurable time
- **URL commands**: `!command` lookups built from URL templates, such as METAR and TAF weather reports
- **URL rewriting**: posts an alternative link by regex rules, such as Twitter → Nitter
- **Per-channel settings**: every URL feature can be switched by channel, with `*` as the default
- **Well-behaved**: throttled output, bounded queues, automatic reconnects, and no fetches from private networks
- **TLS**: for IRC, PostgreSQL, and HTTPS, using Rustls

See [CHANGELOG.md](./CHANGELOG.md) for what has changed between versions.

## Contents

- [Quick start](#quick-start)
- [Commands](#commands)
- [Configuration](#configuration)
  - [Bot settings](#bot-settings)
  - [Privileged users](#privileged-users)
  - [URL commands](#url-commands)
  - [URL database](#url-database)
  - [TLS](#tls)
- [Running](#running)
- [Resource and network limits](#resource-and-network-limits)
  - [Queues and output](#queues-and-output)
  - [HTTP fetching](#http-fetching)
  - [PostgreSQL](#postgresql)
- [Building](#building)
- [License](#license)

## Quick start

```bash
mkdir -p ~/sjmb/config
cp -n config/irc.toml config/sjmb.json ~/sjmb/config/
# Edit both files: at least the server, nicknames, channels, privileged users, and ACLs
cargo run --release --bin sjmb -- --verbose
```

The example configuration logs URLs to a local PostgreSQL database. Either create the [table](#url-database) or set
`url_log_channels` to `false` for your channels.

## Commands

Send these to the bot as private messages. The names below are those of the example configuration, and each can be
changed with the matching `cmd_*` setting. "Main channel" is the one in the `channel` setting.

| Command | Who | Effect |
| --- | --- | --- |
| `invite` | anyone not blacklisted | Invites you to the main channel |
| `mode_o` | anyone | Gives you `+o` on the main channel if you match `mode_o_acl`, otherwise `+v` |
| `mode_v` | anyone | Gives you `+v` on the main channel |
| `version` | anyone | Replies with the bot version |
| `dumpacl` | privileged | Lists the `mode_o_acl` and `auto_o_acl` patterns |
| `join #channel` | privileged | Joins a channel |
| `nick newnick` | privileged | Changes the bot's nickname |
| `reload` | privileged | Reloads `sjmb.json` |
| `say [#channel] text` | privileged | Speaks on the given channel, or on the main channel |

On channels, the bot reacts to links and to [URL commands](#url-commands) such as `!metar efhk`.

## Configuration

The bot uses two configuration files:

- `irc.toml`: IRC connection: server, nick, channels, encoding, TLS, and IRC client throttling options
- `sjmb.json`: bot settings: ACLs, private-message commands, and all URL features

See [`config/irc.toml`](./config/irc.toml) and [`config/sjmb.json`](./config/sjmb.json) for examples. The default paths
are `$HOME/sjmb/config/irc.toml` and `$HOME/sjmb/config/sjmb.json`.

### Bot settings

All settings in `sjmb.json` are required, except `cmd_version`, `privileged_userhosts`, and `url_log_metadata`.

| Setting | Meaning |
| --- | --- |
| `channel` | Main channel for invites, `+o`, `+v`, and `say` |
| `privileged_nicks`, `privileged_userhosts` | Who may use privileged commands, see [below](#privileged-users) |
| `cmd_*` | Names of the private-message commands |
| `mode_o_acl` | `user@host` regexes allowed to request `+o` |
| `auto_o_acl` | `user@host` regexes given `+o` when they join any channel the bot is on |
| `invite_bl_userhost`, `invite_bl_nick` | Regexes of users who are refused an invite |
| `url_regex` | Finds URLs in messages; capture group 1 is the URL |
| `url_blacklist` | URL prefixes to ignore |
| `url_fetch_channels` | Where to show link previews |
| `url_cmd_channels`, `url_cmd_list` | Where to accept [URL commands](#url-commands), and their definitions |
| `url_mut_channels`, `url_mut_list` | Where to rewrite URLs, and the `[regex, replacement]` rules; the first match is used |
| `url_log_channels`, `url_log_db` | Where to log URLs, and the [database](#url-database) connection URL |
| `url_log_metadata` | Save link preview metadata in a shared urlharvest database. Defaults to `false` |
| `url_dup_complain_channels` | Where to point out duplicates; works only where URLs are logged |
| `url_dup_expire_days` | How long a URL counts as a duplicate; 7 days if the channel has no entry |
| `url_dup_timezone` | Time zone of the times in duplicate notices; UTC if the channel has no entry |
| `irc_log_dir` | Currently unused |

The `url_*_channels`, `url_dup_expire_days`, and `url_dup_timezone` maps take channel names as keys, and `*` as the
fallback for other channels. Duplicate notices are written in Finnish.

Nickname and channel lookups follow the server's `CASEMAPPING` (`ascii`, `strict-rfc1459`, or `rfc1459`, the default).
Case-equivalent keys in the same configuration map are rejected when looked up. A change of case mapping after channel
tracking begins causes a reconnect to rebuild state safely.

Bot configuration is limited to 1 MiB. Command names must be unique, nonempty single words, and extraction regexes
(`url_regex` and each `output_filter`) must include capture group 1. Optional captures that did not match are skipped.
URL expiry days must be nonnegative and fit in the timestamp calculations. Missing `cmd_version` defaults to `version`.

### Privileged users

A nickname set to `true` in `privileged_nicks` may use the privileged commands. These can additionally require a
matching `user@host` mask:

```json
"privileged_userhosts": {
  "sjm": ["~sjm@*.example.net", "sjm@my-bouncer.example.org"]
}
```

The nickname must also be enabled in `privileged_nicks`. Masks match the whole, case-sensitive `user@host` string;
`*` matches any sequence and `?` matches one character. Other characters are literal. An empty mask list denies
administrative commands for that nickname. Omitting a nickname from this optional map preserves its existing nick-only
authorization. Replace the example mask in `config/sjmb.json` with your own userhost before using it.
These masks use simple wildcard syntax, with escaped regular expressions used internally. The separate existing ACL
lists, such as `auto_o_acl` and `mode_o_acl`, continue to use regular expressions.

### URL commands

Each entry in `url_cmd_list` defines a channel command, called with a leading `!`:

```json
"metar": {
  "url_tmpl": "https://fi.allmetsat.com/metar-taf/norja-ruotsi-suomi.php?icao={{args[0] | slugify | upper}}",
  "output_filter": "(?im)<b>metar:</b>\\s*(.*)$"
}
```

The bot renders `url_tmpl`, a [Tera](https://keats.github.io/tera/) 2 template, fetches the resulting URL, and replies
with capture group 1 of each `output_filter` match. Templates receive `arg` (the complete command argument string)
and `args` (the whitespace-separated argument list). The Tera 1 `slugify` filter remains available as a compatibility
filter after the Tera 2 migration.

### URL database

URL logging and duplicate checks need a PostgreSQL database with a `url` table. The bot does not create or modify the
schema, nor does it ever delete old rows. A suitable table is:

```sql
create table url (
  id bigint generated always as identity primary key,
  seen bigint not null,  -- Unix time in seconds
  channel text not null,
  nick text not null,
  url text not null
);
create index on url (url, channel, seen);
```

`url_log_db` must always be a valid connection URL, but the bot connects only when it first needs the database.

Set `url_log_metadata` to `true` when `url_log_db` points at a database with the urlharvest schema and the bot's
database role can insert into `url_meta` and use its ID sequence. It applies to original links on channels with both
`url_log_channels` and `url_fetch_channels` enabled. The bot saves the title, language, and description from the preview
response when available. It commits the URL sighting and metadata together, so `urllog_meta` can skip that sighting.

These sightings reach the database after the preview fetch, which can take up to 10 seconds. If the fetch fails,
produces no title, or PostgreSQL rejects the metadata row, the bot can record the sighting for `urllog_meta` to process.

After commit, the info log reports the number of rows inserted into each table. A saved preview produces a message
like `Urllog: inserted 1 row into url and 1 into url_meta url_id=42`. If the metadata insert is rolled back, it reports
`0 into url_meta`. A sighting-only insert reports the `url` count.

### TLS

IRC TLS support is included using Rustls. To enable it, set `use_tls = true` and the server's TLS port (usually `6697`)
in `irc.toml`. Omitting `use_tls` preserves plaintext operation for existing configurations. Normal certificate and
hostname verification remain enabled.

PostgreSQL TLS uses SQLx with Rustls and AWS-LC, which prefers the hybrid post-quantum `X25519MLKEM768` key exchange.
The `url_log_db` connection URL controls `sslmode`. SQLx defaults to `prefer` when no mode is configured, so it tries
TLS first and allows plaintext fallback. The example uses `sslmode=disable` for a local Unix socket. Set
`sslmode=verify-full` to require TLS and verify the server certificate and hostname.

## Running

```bash
cargo run --bin sjmb -- --verbose
```

| Option | Meaning |
| --- | --- |
| `-b`, `--bot-config` | Path of the bot configuration, by default `$HOME/sjmb/config/sjmb.json` |
| `-i`, `--irc-config` | Path of the IRC configuration, by default `$HOME/sjmb/config/irc.toml` |
| `-v`, `--verbose` | Log at info level |
| `-d`, `--debug` | Log at debug level |
| `-t`, `--trace` | Log at trace level |
| `-h`, `--help` | Show the options |

The bot reconnects after connection, registration, or session failures, reloading its state on each attempt. Connection
setup has a 30-second deadline, and IRC registration has a 60-second deadline. Retry delays grow from 2 to 30 seconds
with up to one second of jitter, resetting after the bot has been registered for at least a minute.
The serial worker is scoped to its session and is cancelled when that session ends.

Invalid configuration at startup ends the program with an error. The `reload` command rereads `sjmb.json`, but changes to
`irc.toml` take effect only when the bot reconnects. Reload prepares and validates the replacement before publishing it
and updating command registrations; a failed reload leaves the working settings intact.

Logging defaults to errors only. The selected level applies to `sjmb` code; dependencies follow that level up to INFO.
Thus `-v` retains INFO logging throughout, while `--debug` and `--trace` add detail only from this application and keep
dependencies at INFO.

## Resource and network limits

### Queues and output

One serial application worker handles incoming callbacks and queued operations. The socket loop continues processing IRC
while that worker is waiting for HTTP or PostgreSQL. The input queue holds 256 application events; operation and output
queues each hold 42 items. Server replies used only for protocol or membership tracking do not enter the worker queue.
The JOIN callback subscribes only to JOIN events; chat messages are also delivered to the worker. Generic library
callbacks can use `register_irc_cmd_for` to select commands, or `register_irc_cmd` to receive all commands.
When a queue is full, new work is discarded. Queued requests, operations, and replies expire three minutes after their
original request; moving between queues does not reset that deadline. Work already started may finish, but late replies
are discarded. Overflow counts identify the input, operation, or output queue; aggregate overflow and expiry counts are
logged every 30 seconds at error level. There are no per-user or per-channel request budgets.
Outgoing text is normalized to one line and limited to 400 UTF-8 bytes (or less
when the target requires more space). Each channel message examines at most four URL matches; each URL command produces
at most four matching replies.

All application output uses the throttled output queue. After each batch of 16 commands, a PING checkpoint must receive
its matching PONG within 20 seconds before more application output is passed to the IRC library. This bounds our
contribution to the library's internal queue without modifying that dependency. The library still owns its protocol
traffic, automatic CTCP replies, and incoming framing; its internal buffers are not replaced with bounded buffers.
Automatic CTCP replies remain enabled as an accepted tradeoff: they bypass the application's limits, and the library
also replies to channel-directed queries in that channel. Occasional queries are harmless; sustained queries can
create an outgoing backlog or channel flooding.
Pending operator grants are discarded if channel membership changed since the triggering message arrived, and channel
operator state is updated from server messages rather than presumed from successful queue submission.
The bot maintains this state itself; the IRC library's redundant `channel-lists` feature is disabled.

### HTTP fetching

HTTP fetching uses a shared client, a 5-second connection timeout, and a 10-second overall timeout covering DNS, redirects,
and response reading. URLs are limited to 4 KiB with at most five redirects. Page titles and URL commands accept text
and XHTML responses. X and YouTube previews use JSON.
The first 1 MiB of decompressed response bytes is retained, decoded according to the response charset, and bounded to
1 MiB of UTF-8 text. Reading stops at the limit: a large page can still yield a title or complete URL-command records.
A capture ending exactly at a truncated body boundary is skipped because it may be incomplete. Title extraction uses
HTML tokenization without building a DOM or walking nested elements recursively. Fetches use HTTP/1.1, as some sites
fail with HTTP/2.

For public post links on `x.com` and `twitter.com`, the bot sends the post ID in a canonical URL to `publish.x.com`
and uses the returned author and post text as the preview. Unavailable posts and responses with no post text are
skipped. The preview uses the existing channel settings. [X oEmbed documentation](https://docs.x.com/x-for-websites/oembed-api)

For YouTube watch, Shorts, live, embed, and `youtu.be` links, the bot looks up the video ID via `www.youtube.com/oembed`
and displays the returned title. Videos with no available title are skipped. The lookup uses the existing channel
settings and works without an API key. [YouTube oEmbed endpoint](https://oembed.org/providers/youtube)

For Instagram post and Reel links, the bot prefers a useful Open Graph title (`og:title`) from the page and falls
back to its HTML title. The same title is saved when `url_log_metadata` applies.

The same destination policy applies to titles, command templates, rewritten URLs, and every redirect. HTTP/HTTPS URLs
with embedded credentials are rejected. Literal addresses and the addresses returned by the connection's DNS resolver
must pass the public-address policy; a hostname with any rejected answer is refused. Environment HTTP proxies are
disabled so connections cannot bypass this policy. Nonstandard public HTTP ports remain supported.

The conservative address policy excludes IPv4 private ranges, `0.0.0.0/8`, `100.64.0.0/10`, `127.0.0.0/8`, link-local
`169.254.0.0/16`, special protocol assignments `192.0.0.0/24`, deprecated `192.88.99.0/24`, benchmarking
`198.18.0.0/15`, documentation prefixes, multicast, and reserved space. IPv6 is restricted to native global unicast
`2000::/3`, excluding special assignments `2001::/23`, documentation `2001:db8::/32` and `3fff::/20`, and 6to4
`2002::/16`. This also excludes IPv6 loopback, unspecified, ULA, link-local, multicast, NAT64 and IPv4-mapped addresses,
including mapped public IPv4 addresses. These intentionally conservative exclusions follow the
[IANA IPv4](https://www.iana.org/assignments/iana-ipv4-special-registry/) and
[IPv6](https://www.iana.org/assignments/iana-ipv6-special-registry/) special-purpose registries.

### PostgreSQL

PostgreSQL connects lazily, so an outage does not prevent IRC startup. Pool acquisition is limited to 3 seconds;
connections use a 5-second statement timeout and a 1-second lock timeout. Each database job has an 8-second overall
deadline. Failed inserts/checks are logged and processing continues, without application-level retries.

## Building

Requires a recent stable Rust toolchain with edition 2024 support. `rust-toolchain.toml` selects the stable channel.

```bash
cargo build --release
./install.sh    # copies the release binary to ~/sjmb/bin
```

Other builds:

```bash
cargo build --profile minsize    # optimized for size
./build-mips                     # cross-build for mipsel-unknown-linux-musl, requires `cross`
```

Checks to run before committing:

```bash
cargo fmt
cargo check
cargo clippy --all-targets --all-features
cargo test
```

To check whether direct dependency updates are available, use `cargo outdated --root-deps-only`.

## License

Licensed under either the [MIT license](./LICENSE-MIT) or the [Apache License 2.0](./LICENSE), at your option.
