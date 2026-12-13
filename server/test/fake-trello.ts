// Points the one host the connector calls at a stub, so a test can run the real server with no
// network. Node loads this before the app with `--import`, and the app itself reads no env var.
const real = globalThis.fetch
const HOST = 'https://api.trello.com'
const target = process.env.STUB_TRELLO ?? ''

if (target !== '') {
  globalThis.fetch = ((input, init) => {
    const url = typeof input === 'string' ? input : input instanceof URL ? input.href : input.url

    return real(url.startsWith(HOST) ? url.replace(HOST, target) : input, init)
  }) as typeof fetch
}
