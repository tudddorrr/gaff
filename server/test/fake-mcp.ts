// Points the one host the Trello connector calls at a stub, so a test runs the real server with no
// network. Node loads this before the app with `--import`, and the app itself reads no env var.
const real = globalThis.fetch
const HOST = 'https://mcp.trello.com'
const target = process.env.STUB_MCP ?? ''

if (target !== '') {
  globalThis.fetch = (input, init) => {
    const url = typeof input === 'string' ? input : 'href' in input ? input.href : input.url

    return real(url.startsWith(HOST) ? url.replace(HOST, target) : input, init)
  }
}
