import { readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { basename, join } from 'node:path'

const dir = process.argv[2]
const repo = process.argv[3] ?? basename(dir)
const worktree = process.argv[4] ?? ''

if (!dir) {
  console.error('usage: node .agents/skills/demo/gallery.mjs <run dir> [repo] [worktree]')
  process.exit(1)
}

const label = worktree ? `${repo} (${worktree})` : repo

const title = (name) => name.replaceAll('_', ' ').replace(/^./, (c) => c.toUpperCase())

const suites = readdirSync(dir, { withFileTypes: true })
  .filter((entry) => entry.isDirectory())
  .map((entry) => entry.name)
  .sort()
  .map((suite) => ({
    suite,
    flows: readdirSync(join(dir, suite))
      .filter((file) => file.endsWith('.mp4'))
      .sort()
      .map((file) => {
        const name = basename(file, '.mp4')
        const description = readFileSync(join(dir, suite, `${name}.txt`), 'utf8').trim()

        return { name, suite, title: title(name), description, file: `${suite}/${file}` }
      }),
  }))
  .filter((entry) => entry.flows.length > 0)

const flows = suites.flatMap((entry) => entry.flows)
const page = `<!doctype html>
<html lang="en">
<meta charset="utf-8">
<title>${label} · demos</title>
<style>
  :root { color-scheme: dark }
  *, *::before, *::after { box-sizing: border-box }
  html, body { height: 100% }
  body { margin: 0; display: flex; background: #18181b; color: #e4e4e7; font: 14px/1.5 -apple-system, system-ui, sans-serif }
  aside { flex: 0 0 440px; border-right: 1px solid #27272a; padding: 28px 16px 28px 24px; overflow-y: auto }
  .repo { font-size: 15px; font-weight: 600; margin: 0 0 20px; color: inherit }
  main { flex: 1; min-width: 0; overflow-y: auto; display: flex; justify-content: center; padding: 28px 32px 36px }
  .stage { width: min(100%, calc(62vh * 16 / 9)) }
  .suite { font-size: 11px; font-weight: 600; letter-spacing: 0.08em; text-transform: uppercase; color: #a1a1aa; margin: 18px 0 4px }
  .suite:first-child { margin-top: 0 }
  h1 { font-size: 15px; font-weight: 600; margin: 0 0 4px }
  p { margin: 0; color: #a1a1aa }
  video { display: block; width: 100%; height: auto; background: #000; border: 1px solid #3f3f46; border-radius: 6px; margin: 18px 0 16px }
  nav { display: flex; align-items: center; gap: 8px }
  button { background: #27272a; color: inherit; border: 1px solid #3f3f46; border-radius: 5px; padding: 6px 10px; font: inherit; cursor: pointer }
  #prev, #next { width: 32px; height: 32px; padding: 0; display: inline-flex; align-items: center; justify-content: center; font-size: 16px; line-height: 1 }
  button:hover { background: #3f3f46; border-color: #52525b }
  button.on { background: #fafafa; color: #18181b; border-color: transparent }
  .count { color: #a1a1aa; min-width: 56px; text-align: center }
  .spacer { flex: 1 }
  ul { list-style: none; padding: 0; margin: 0 }
  li.flow { padding: 4px 8px; margin-left: -8px; border-radius: 5px; color: #a1a1aa; cursor: pointer }
  li.flow:hover { color: #e4e4e7; background: #27272a }
  li.flow.on { color: #fafafa; background: #27272a }
</style>
<aside>
  <p class="repo">${worktree || repo}</p>
  <ul id="list"></ul>
</aside>
<main>
  <div class="stage">
    <h1 id="title"></h1>
    <p id="description"></p>
    <video id="video" controls autoplay muted loop playsinline></video>
    <nav>
      <button id="prev" title="Previous (left arrow)">‹</button>
      <span class="count" id="count"></span>
      <button id="next" title="Next (right arrow)">›</button>
      <span class="spacer"></span>
      <button data-rate="0.25">0.25×</button>
      <button data-rate="0.5">0.5×</button>
      <button data-rate="0.75">0.75×</button>
      <button data-rate="1" class="on">1×</button>
    </nav>
  </div>
</main>
<script>
  const label = ${JSON.stringify(label)}
  const suites = ${JSON.stringify(suites, null, 2)}
  const flows = suites.flatMap((group) => group.flows)
  let index = 0
  let rate = Number(sessionStorage.getItem('gaff-rate') ?? 1)

  const el = (id) => document.getElementById(id)

  function list() {
    const nodes = []
    let i = 0

    for (const group of suites) {
      const heading = document.createElement('li')
      heading.className = 'suite'
      heading.textContent = group.suite
      nodes.push(heading)

      for (const flow of group.flows) {
        const at = i++
        const item = document.createElement('li')
        item.className = 'flow' + (at === index ? ' on' : '')
        item.textContent = (at + 1) + '. ' + flow.title
        item.onclick = () => {
          index = at
          render()
        }
        nodes.push(item)
      }
    }

    el('list').replaceChildren(...nodes)
    nodes.find((node) => node.classList.contains('on'))?.scrollIntoView({ block: 'nearest' })
  }

  function render() {
    const flow = flows[index]
    document.title = label + ' · ' + flow.title
    el('title').textContent = flow.title
    el('description').textContent = flow.description
    el('count').textContent = flows.length > 0 ? (index + 1) + ' / ' + flows.length : '0 / 0'
    el('video').src = flow.file
    el('video').playbackRate = rate
    el('video').play()
    list()
  }

  function step(delta) {
    if (flows.length === 0) return
    index = (index + delta + flows.length) % flows.length
    render()
  }

  function setRate(value) {
    rate = value
    sessionStorage.setItem('gaff-rate', String(value))
    el('video').playbackRate = value
    document.querySelectorAll('[data-rate]').forEach((button) => {
      button.classList.toggle('on', Number(button.dataset.rate) === value)
    })
  }

  el('prev').onclick = () => step(-1)
  el('next').onclick = () => step(1)
  document.querySelectorAll('[data-rate]').forEach((button) => {
    button.onclick = () => setRate(Number(button.dataset.rate))
  })
  addEventListener('keydown', (event) => {
    if (event.key === 'ArrowLeft') step(-1)
    if (event.key === 'ArrowRight') step(1)
  })

  setRate(rate)
  if (flows.length > 0) render()
</script>
</html>
`

writeFileSync(join(dir, 'index.html'), page)
console.log(join(dir, 'index.html'))
