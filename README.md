# Gaff

An open-source desktop app for documents that agents keep up to date with context from work tools. You write markdown, your agent reads Trello cards when you ask, and a teammate edits the same document live.

Local first. Documents stay on your disk until you share one. No account, no telemetry, no network contact before that.

The web build is dropped for now. A browser cannot own a local database, so it would lose both local-first and agents.

[PLAN.md](PLAN.md) is what is left to build for v1, including comments and other work tools. [AGENTS.md](AGENTS.md) holds the stack, invariants, and conventions.

## Run

```
pnpm -C server install
sh scripts/dev.sh
```

The server binds a port the OS picks and publishes it in `server.url` inside the data directory. The client reads that file, so nothing needs configuring.

## Self-host

`docker/` holds an example: one container, one volume, Caddy in front for TLS. Copy it and adjust it to your host.

```
cp docker/.env.example docker/.env
docker compose -f docker/compose.example.yaml up --build
```

Publishing it needs account support, which does not exist yet.

## Licence

MIT OR Apache-2.0, at your option. Contributions carry a DCO sign-off.
