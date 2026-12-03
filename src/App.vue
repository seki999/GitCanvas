<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import { useWorkspace, openRepo, read, mutate, type Commit, type FileStatus, type Request, type Status } from './model'
import { translate } from './i18n'
import { buildGraph, edgePath, laneColor, laneX } from './graph'
import mark from './mark.svg'
import VirtualRows from './VirtualRows.vue'

const store = useWorkspace()
const t = (key: string) => translate(store.language, key)
const name = (path: string) => path.split(/[\\/]/).filter(Boolean).at(-1) ?? path
const view = ref('history')
const status = ref<Status>({ branch: '', files: [] })
const commits = ref<Commit[]>([])
const refs = ref<string[]>([])
const stashList = ref<string[]>([])
const details = ref('')
const reflog = ref('')
const reflogPage = ref(0)
const search = ref('')
const appliedSearch = ref('')
const scroller = ref<HTMLDivElement>()
const scroll = ref(0)
const height = ref(400)
const pageSize = 240
const rowHeight = 36
const more = ref(false)
const loading = ref(false)
const working = ref(false)
const error = ref('')
const selectedCommit = ref<Commit>()
const selectedFile = ref<FileStatus>()
const staged = ref(false)
const lineMode = ref(false)
const chosenLines = ref<number[]>([])
const message = ref('')
const amend = ref(false)
const form = ref('')
const formName = ref('')
const target = ref('')
const cloneUrl = ref('')
const resetMode = ref('mixed')
const sequence = ref('merge')
const menu = ref<{ x: number; y: number; items: { label: string; run: () => void }[] }>()
const searchBox = ref<HTMLInputElement>()
let refreshToken = 0
let detailToken = 0
let observer: ResizeObserver | undefined
let searchTimer: ReturnType<typeof setTimeout> | undefined
const graph = computed(() => appliedSearch.value ? [] : buildGraph(commits.value))
const width = computed(() => appliedSearch.value ? 0 : Math.min(330, 28 + 15 * graph.value.reduce(
  (max, row) => Math.max(max, row.node, ...row.edges.map(edge => edge.to)), 0)))
const start = computed(() => Math.max(0, Math.floor(scroll.value / rowHeight) - 6))
const visible = computed(() => commits.value.slice(start.value, start.value + Math.ceil(height.value / rowHeight) + 13))
const diffLines = computed(() => details.value.split('\n'))
const diffColumns = computed(() => Math.min(16_000, 12 + diffLines.value.reduce(
  (max, line) => Math.max(max, line.length + 3 * (line.split('\t').length - 1)), 0)))
const patchClass = (line: string) => line.startsWith('+') ? 'addition' :
  line.startsWith('-') ? 'deletion' : line.startsWith('@@') ? 'hunk' : ''

const fileGroups = computed(() => [
  { label: 'conflicts', staged: false, files: status.value.files.filter(file => file.conflict) },
  { label: 'unstaged', staged: false, files: status.value.files.filter(file => !file.conflict && file.worktree !== ' ') },
  { label: 'staged', staged: true, files: status.value.files.filter(file => !file.conflict && ![' ', '?'].includes(file.index)) },
])
const fileRows = computed(() => fileGroups.value.flatMap(group => {
  if (!group.files.length) return []
  const heading = { kind: 'heading' as const, label: group.label, count: group.files.length }
  const files = group.files.map(file => ({ kind: 'file' as const, file, staged: group.staged }))
  return [heading, ...files]
}))
const actions = ['checkout', 'branch', 'merge', 'rebase', 'cherryPick', 'revert', 'reset', 'stash', 'stashPop', 'tag', 'sequence']
const firstHunk = computed(() => diffLines.value.findIndex(line => line.startsWith('@@ ')))
const canUseLines = computed(() => !!selectedFile.value && !selectedFile.value.conflict &&
  firstHunk.value >= 0 && !/(^|\n)\\ No newline/.test(details.value))

function report(reason: unknown) {
  const code = typeof reason === 'string' && /^[a-z_]+$/.test(reason) ? reason : 'failed'
  if (code !== 'cancelled') error.value = code
  return code
}

function clearDetail() {
  detailToken++
  details.value = ''
  selectedCommit.value = undefined
  selectedFile.value = undefined
  lineMode.value = false
  chosenLines.value = []
}

async function chooseRepo(kind: string, recent?: string) {
  if (working.value) return
  error.value = ''
  try {
    const picked = recent ?? await open({ directory: true, multiple: false, title: t('folder') })
    if (typeof picked !== 'string') return
    working.value = true
    const repo = await openRepo(picked, kind === 'clone' ? { kind, name: formName.value, url: cloneUrl.value } : { kind }, store.language)
    store.open(repo)
    store.record(kind, 'success')
    form.value = ''
    cloneUrl.value = ''
  } catch (reason) {
    const code = report(reason)
    if (code !== 'cancelled') store.record(kind, code)
  } finally {
    working.value = false
  }
}

async function refresh() {
  if (!store.active) return
  const repo = store.active
  const token = ++refreshToken
  loading.value = true
  const results = await Promise.allSettled([
    read<Status>(repo, { kind: 'status' }),
    read<Commit[]>(repo, { kind: 'history', skip: 0, limit: pageSize + 1, query: appliedSearch.value }),
    read<string[]>(repo, { kind: 'refs' }),
    read<string>(repo, { kind: 'stashes' }),
  ] as const)
  if (token !== refreshToken) return
  loading.value = false
  const [state, history, references, stashes] = results
  if (state.status === 'fulfilled') status.value = state.value
  if (history.status === 'fulfilled') {
    commits.value = history.value.slice(0, pageSize)
    more.value = history.value.length > pageSize
  }
  if (references.status === 'fulfilled') refs.value = references.value
  if (stashes.status === 'fulfilled') stashList.value = stashes.value.split('\n').filter(Boolean)
  const failure = results.find(result => result.status === 'rejected')
  if (failure?.status === 'rejected' && !error.value) report(failure.reason)
}

async function loadMore() {
  if (loading.value || !store.active) return
  const token = refreshToken
  loading.value = true
  try {
    const page = await read<Commit[]>(store.active, { kind: 'history', skip: commits.value.length, limit: pageSize + 1, query: appliedSearch.value })
    if (token !== refreshToken) return
    const existing = new Set(commits.value.map(item => item.id))
    commits.value.push(...page.slice(0, pageSize).filter(item => !existing.has(item.id)))
    more.value = page.length > pageSize && page.some(item => !existing.has(item.id))
  } catch (reason) {
    if (token === refreshToken) report(reason)
  } finally {
    if (token === refreshToken) loading.value = false
  }
}

async function loadReflog(page = reflogPage.value) {
  const repo = store.active
  if (!repo) return
  try {
    const data = await read<string>(repo, { kind: 'reflog', skip: page * 100 })
    if (repo !== store.active) return
    reflogPage.value = page
    reflog.value = data
  } catch (reason) {
    if (repo === store.active) report(reason)
  }
}

async function inspect(request: Request) {
  const token = ++detailToken
  details.value = ''
  try {
    const data = await read<string>(store.active, request)
    if (token === detailToken) details.value = data
  } catch (reason) {
    if (token === detailToken) report(reason)
  }
}

function selectCommit(item: Commit) {
  clearDetail()
  selectedCommit.value = item
  void inspect({ kind: 'commit', id: item.id })
}

function selectFile(file: FileStatus, inIndex: boolean) {
  clearDetail()
  selectedFile.value = file
  staged.value = inIndex
  void inspect({ kind: 'diff', path: file.path, staged: inIndex, reverse: false })
}

function toggleLines() {
  const file = selectedFile.value
  if (!file) return
  lineMode.value = !lineMode.value
  chosenLines.value = []
  void inspect({ kind: 'diff', path: file.path, staged: staged.value, reverse: lineMode.value && staged.value })
}

async function execute(action: Request) {
  if (!store.active || working.value) return
  const repo = store.active
  const file = selectedFile.value
  const inIndex = staged.value
  working.value = true
  error.value = ''
  try {
    await mutate(repo, action, store.language)
    store.record(action.kind, 'success')
    form.value = ''
    if (action.kind === 'commit') {
      message.value = ''
      amend.value = false
    }
  } catch (reason) {
    const code = report(reason)
    if (code !== 'cancelled') store.record(action.kind, code)
  } finally {
    working.value = false
    if (store.active === repo) {
      clearDetail()
      await refresh()
      const current = status.value.files.find(candidate => candidate.path === file?.path)
      if (current && view.value === 'workspace') {
        const showIndex = inIndex && ![' ', '?'].includes(current.index)
        selectFile(current, showIndex || current.worktree === ' ')
      }
      if (view.value === 'reflog') void loadReflog()
    }
  }
}

function actionForm(kind: string, value = '') {
  if (working.value) return
  error.value = ''
  form.value = kind
  formName.value = ''
  target.value = value || (kind === 'stashPop' ? stashList.value[0] ?? '' : kind === 'reset' || kind === 'tag' ? 'HEAD' : '')
  menu.value = undefined
}

function submitAction() {
  const kind = form.value
  if (kind === 'clone') return chooseRepo('clone')
  if (kind === 'branch' || kind === 'tag') return execute({ kind, name: formName.value, target: target.value })
  if (kind === 'stash') return execute({ kind, message: formName.value })
  if (kind === 'checkout') return execute({ kind, branch: target.value })
  return execute({ kind, target: target.value, mode: resetMode.value })
}

function fileAction(file: FileStatus, inIndex: boolean) {
  return execute({ kind: inIndex ? 'unstage' : 'stage', path: file.path })
}

function context(event: MouseEvent, items: NonNullable<typeof menu.value>['items']) {
  menu.value = { x: Math.min(event.clientX, innerWidth - 215), y: Math.min(event.clientY, innerHeight - items.length * 36 - 10), items }
}

function commitContext(event: MouseEvent, item: Commit) {
  context(event, ['branch', 'tag', 'merge', 'rebase', 'cherryPick', 'revert', 'reset']
    .map(kind => ({ label: kind, run: () => actionForm(kind, item.id) })))
}

function setView(next: string) {
  if (next === view.value) return
  clearDetail()
  view.value = next
  if (next === 'reflog') void loadReflog()
}

function keydown(event: KeyboardEvent) {
  if (event.key === 'Escape') { menu.value = undefined; if (!working.value) form.value = ''; return }
  if (event.key === 'F5') { event.preventDefault(); void refresh(); return }
  if (!event.ctrlKey || event.altKey) return
  if (event.key.toLowerCase() === 'o') { event.preventDefault(); void chooseRepo('open') }
  if (event.key.toLowerCase() === 'f' && store.active) {
    event.preventDefault()
    setView('history')
    void nextTick(() => searchBox.value?.focus())
  }
}

watch(() => store.active, () => {
  refreshToken++
  loading.value = false
  status.value = { branch: '', files: [] }
  commits.value = []
  refs.value = []
  stashList.value = []
  reflog.value = ''
  reflogPage.value = 0
  more.value = false
  error.value = ''
  scroll.value = 0
  message.value = ''
  amend.value = false
  clearDetail()
  void refresh()
  if (view.value === 'reflog') void loadReflog()
})
watch(search, value => {
  clearTimeout(searchTimer)
  searchTimer = setTimeout(() => {
    appliedSearch.value = value.trim()
    if (scroller.value) scroller.value.scrollTop = 0
    clearDetail()
    void refresh()
  }, 260)
})
watch(scroller, element => {
  observer?.disconnect()
  if (element) {
    height.value = element.clientHeight
    scroll.value = element.scrollTop
    observer?.observe(element)
  }
})
watch(() => store.language, value => {
  document.documentElement.lang = value === 'zh' ? 'zh-CN' : value
  localStorage.setItem('gitcanvas.language', value)
}, { immediate: true })
watch(() => store.theme, value => {
  document.documentElement.dataset.theme = value
  localStorage.setItem('gitcanvas.theme', value)
}, { immediate: true })
onMounted(() => {
  observer = new ResizeObserver(entries => { height.value = entries[0].contentRect.height })
  if (scroller.value) observer.observe(scroller.value)
  window.addEventListener('keydown', keydown)
})
onUnmounted(() => {
  observer?.disconnect()
  clearTimeout(searchTimer)
  window.removeEventListener('keydown', keydown)
})
</script>

<template>
  <div class="shell" @click="menu = undefined">
    <header class="topbar">
      <div class="brand"><img :src="mark" alt=""><strong>GitCanvas</strong></div>
      <nav class="tools">
        <button @click="chooseRepo('open')" :disabled="working" title="Ctrl+O"><span>⊕</span> {{ t('open') }}</button>
        <button @click="actionForm('clone')" :disabled="working">{{ t('clone') }}</button>
        <button @click="chooseRepo('init')" :disabled="working">{{ t('init') }}</button>
        <i></i>
        <button @click="refresh" :disabled="!store.active || loading" title="F5"><span>↻</span> {{ t('refresh') }}</button>
        <button v-for="kind in ['fetch','pull','push']" :key="kind" @click="execute({ kind })" :disabled="!store.active || working">{{ t(kind) }}</button>
      </nav>
      <div class="settings">
        <button class="icon" @click="store.theme = store.theme === 'light' ? 'dark' : 'light'" :aria-label="t('theme')" :title="t('theme')">◐</button>
        <select v-model="store.language" :aria-label="t('language')"><option value="en">English</option><option value="zh">简体中文</option><option value="ja">日本語</option></select>
      </div>
    </header>
    <div class="frame">
      <aside class="sidebar">
        <h2>{{ t('repositories') }}</h2>
        <button v-for="repo in store.recent" :key="repo" :class="{ active: repo === store.active }" :title="repo"
          @click="store.tabs.includes(repo) ? store.active = repo : chooseRepo('open', repo)">
          <span class="repo-icon">◇</span><span class="truncate">{{ name(repo) }}</span>
        </button>
        <h2>{{ t('workspace') }}</h2>
        <button v-for="(section, index) in ['history','workspace','references','reflog','logs']" :key="section"
          :class="{ active: section === view }" @click="setView(section)">
          <span class="repo-icon">{{ ['⌘','≡','⑂','◷','⋯'][index] }}</span> {{ t(section) }}
          <span v-if="section === 'workspace' && status.files.length" class="count">{{ status.files.length }}</span>
        </button>
        <div v-if="store.active" class="branch-label" :title="status.branch">⑂ <span class="truncate">{{ status.branch }}</span></div>
      </aside>
      <main>
        <div class="tabs" v-if="store.tabs.length">
          <div v-for="repo in store.tabs" :key="repo" class="tab" :class="{ 'current-tab': repo === store.active }">
            <button class="truncate" :title="repo" @click="store.active = repo">{{ name(repo) }}</button>
            <button class="tab-close" :aria-label="t('close')" @click="store.close(repo)">×</button>
          </div>
        </div>
        <div v-if="error" class="notice" role="alert"><span>{{ t(error) }}</span><button class="icon" :aria-label="t('close')" @click="error = ''">×</button></div>
        <section v-if="view === 'logs'" class="fill reference-panel">
          <h1>{{ t('logs') }}</h1>
          <p v-if="!store.log.length" class="muted">{{ t('noActivity') }}</p>
          <div v-for="(item, index) in store.log" :key="index" class="activity">
            <time>{{ new Date(item.at).toLocaleTimeString(store.language) }}</time><strong>{{ t(item.action) }}</strong><span>{{ t(item.result) }}</span>
          </div>
        </section>
        <div v-else-if="!store.active" class="empty">
          <img :src="mark" alt="">
          <h1>{{ t('empty') }}</h1>
          <p>{{ t('openInGit') }}</p>
          <div class="button-row">
            <button class="primary" @click="chooseRepo('open')" :disabled="working">{{ t('open') }}</button>
            <button @click="actionForm('clone')" :disabled="working">{{ t('clone') }}</button>
            <button @click="chooseRepo('init')" :disabled="working">{{ t('init') }}</button>
          </div>
        </div>
        <template v-else>
          <div class="section-head">
            <h1>{{ t(view) }}</h1>
            <input v-if="view === 'history'" ref="searchBox" v-model="search" type="search" :placeholder="t('search')" :aria-label="t('search')">
            <details class="action-dropdown">
              <summary>{{ t('actions') }} ▾</summary>
              <div><button v-for="kind in actions" :key="kind" :disabled="working" @click="($event.currentTarget as HTMLElement).closest('details')?.removeAttribute('open'); actionForm(kind)">{{ t(kind) }}</button></div>
            </details>
          </div>
          <div v-if="view === 'history'" class="history">
            <div class="history-table">
              <div class="table-heading" :style="{ gridTemplateColumns: width + 'px minmax(0,1fr) 85px 110px 92px' }">
                <span></span><span>{{ t('message') }}</span><span>SHA</span><span></span><span></span>
              </div>
              <div ref="scroller" class="scroll" @scroll="scroll = ($event.target as HTMLElement).scrollTop">
                <p v-if="!commits.length" class="placeholder">{{ t(loading ? 'loading' : 'noCommits') }}</p>
                <div class="virtual" :style="{ height: commits.length * rowHeight + 'px' }">
                  <button v-for="(item, index) in visible" :key="item.id" class="commit-row"
                    :class="{ selected: selectedCommit?.id === item.id }"
                    :style="{ top: (start + index) * rowHeight + 'px', gridTemplateColumns: width + 'px minmax(0,1fr) 85px 110px 92px' }"
                    @click="selectCommit(item)" @contextmenu.prevent="commitContext($event, item)">
                    <svg v-if="graph[start + index]" :width="width" height="36" aria-hidden="true">
                      <path v-for="(edge, key) in graph[start + index].edges" :key="key" :d="edgePath(edge)" :stroke="laneColor(edge.color)" fill="none" stroke-width="1.8"/>
                      <circle :cx="laneX(graph[start + index].node)" cy="18" r="4" :fill="laneColor(graph[start + index].color)"/>
                    </svg><span v-else></span>
                    <span class="subject truncate" :title="item.subject"><b v-if="item.refs" class="ref-pill" :title="item.refs">{{ item.refs }}</b>{{ item.subject }}</span>
                    <code>{{ item.id.slice(0, 8) }}</code><span class="truncate" :title="item.author">{{ item.author }}</span><time>{{ item.date.slice(0, 10) }}</time>
                  </button>
                </div>
                <button v-if="more" class="more" :disabled="loading" @click="loadMore">{{ t(loading ? 'loading' : 'loadMore') }}</button>
              </div>
            </div>
            <section class="inspector">
              <div v-if="selectedCommit" class="inspector-head"><strong class="truncate">{{ selectedCommit.subject }}</strong><code>{{ selectedCommit.id.slice(0, 12) }}</code></div>
              <VirtualRows v-if="details" v-slot="{ row: line }" class="patch" :rows="diffLines" :row-height="22"
                :columns="diffColumns" :reset-key="selectedCommit?.id">
                <div class="diff-row" :class="patchClass(line)">{{ line || ' ' }}</div>
              </VirtualRows>
              <p v-else class="placeholder">{{ t('selectCommit') }}</p>
            </section>
          </div>
          <div v-else-if="view === 'workspace'" class="workarea">
            <section class="file-panel">
              <VirtualRows v-if="fileRows.length" v-slot="{ row }" :rows="fileRows" :row-height="32" :reset-key="store.active">
                <h2 v-if="row.kind === 'heading'">{{ t(row.label) }} <span class="count">{{ row.count }}</span></h2>
                <button v-else class="file-row"
                  :class="{ selected: selectedFile?.path === row.file.path && staged === row.staged }"
                  :title="row.file.original ? row.file.original + ' → ' + row.file.path : row.file.path"
                  @click="selectFile(row.file, row.staged)"
                  @contextmenu.prevent="context($event, [{ label: row.staged ? 'unstage' : 'stage', run: () => row.kind === 'file' && fileAction(row.file, row.staged) }])">
                  <code :class="{ conflict: row.file.conflict }">{{ row.file.index + row.file.worktree }}</code>
                  <span class="truncate">{{ row.file.path }}</span>
                </button>
              </VirtualRows>
              <p v-else class="placeholder fill">{{ t(loading ? 'loading' : 'noFiles') }}</p>
              <form class="commit-form" @submit.prevent="execute({ kind: 'commit', message, amend })">
                <label for="message">{{ t('message') }}</label><textarea id="message" v-model="message" rows="3" required></textarea>
                <label class="check"><input v-model="amend" type="checkbox">{{ t('amend') }}</label>
                <button class="primary" :disabled="working || !message.trim()">{{ t('commit') }}</button>
              </form>
            </section>
            <section class="inspector">
              <template v-if="selectedFile">
                <div class="inspector-head">
                  <strong class="truncate" :title="selectedFile.path">{{ selectedFile.path }}</strong>
                  <button :disabled="working" @click="fileAction(selectedFile, staged)">{{ t(staged ? 'unstage' : 'stage') }}</button>
                  <button v-if="canUseLines || lineMode" :aria-pressed="lineMode" @click="toggleLines">{{ t('lines') }}</button>
                </div>
                <div v-if="selectedFile.conflict" class="conflict-tools">
                  <p>{{ t('manualConflict') }}</p>
                  <button v-for="side in ['ours','theirs']" :key="side" :disabled="working"
                    @click="execute({ kind: 'resolve', side, path: selectedFile.path })">{{ t(side) }}</button>
                </div>
                <div v-if="lineMode" class="line-tools">
                  <button class="primary" :disabled="!chosenLines.length || working" @click="execute({ kind: 'stageLines', path: selectedFile.path, staged, snapshot: details, lines: chosenLines })">
                    {{ t(staged ? 'unstageLines' : 'stageLines') }}
                  </button>
                </div>
                <VirtualRows v-if="details" v-slot="{ row: line, index }" class="patch" :rows="diffLines" :row-height="22"
                  :columns="diffColumns" :reset-key="selectedFile.path">
                  <label class="diff-row" :class="patchClass(line)">
                    <input v-if="lineMode && index > firstHunk && /^[+-]/.test(line)" v-model="chosenLines" type="checkbox" :value="index" :aria-label="line">
                    <span>{{ line || ' ' }}</span>
                  </label>
                </VirtualRows>
                <p v-else class="placeholder">{{ t('noDiff') }}</p>
              </template>
              <p v-else class="placeholder">{{ t('selectFile') }}</p>
            </section>
          </div>
          <div v-else-if="view === 'references'" class="fill reference-panel">
            <h2>{{ t('branchRefs') }}</h2>
            <button v-for="reference in refs" :key="reference" class="reference" @click="actionForm('merge', reference)"
              @contextmenu.prevent="context($event, ['checkout','merge','rebase','reset'].map(kind => ({ label: kind, run: () => actionForm(kind, reference) })))">⑂ {{ reference }}</button>
            <h2>{{ t('stashes') }}</h2>
            <button v-for="entry in stashList" :key="entry" class="reference" @click="actionForm('stashPop', entry)">{{ entry }}</button>
          </div>
          <div v-else class="fill reference-panel">
            <pre>{{ reflog }}</pre>
            <div class="button-row"><button v-if="reflogPage" @click="loadReflog(reflogPage - 1)">← {{ reflogPage }}</button>
              <button v-if="reflog.trim().split('\n').length === 100" @click="loadReflog(reflogPage + 1)">{{ t('loadMore') }}</button></div>
          </div>
        </template>
      </main>
    </div>
    <footer><span class="online"></span><span>{{ working || loading ? t('loading') : store.active || 'GitCanvas' }}</span></footer>
    <div v-if="form" class="overlay" @click.self="!working && (form = '')">
      <form class="dialog" role="dialog" aria-modal="true" :aria-label="t(form)" @submit.prevent="submitAction">
        <h2>{{ t(form) }}</h2>
        <p v-if="error" class="dialog-error" role="alert">{{ t(error) }}</p>
        <label v-if="form === 'clone'">{{ t('remote') }}<input v-model="cloneUrl" type="text" autocomplete="off" required></label>
        <label v-if="['clone','branch','tag','stash'].includes(form)">{{ t(form === 'clone' ? 'folderName' : form === 'stash' ? 'message' : 'name') }}
          <input v-model="formName" :required="form !== 'stash'" autocomplete="off"></label>
        <label v-if="!['clone','stash','sequence'].includes(form)">{{ t(form === 'stashPop' ? 'stashes' : 'target') }}<input v-model="target" :list="form === 'stashPop' ? 'stashes' : 'references'" :required="form !== 'branch'"></label>
        <datalist id="references"><option v-for="reference in refs" :key="reference" :value="reference"></option></datalist>
        <datalist id="stashes"><option v-for="entry in stashList" :key="entry" :value="entry"></option></datalist>
        <label v-if="form === 'reset'">{{ t('reset') }}<select v-model="resetMode"><option v-for="mode in ['soft','mixed','hard']" :key="mode" :value="mode">{{ t(mode) }}</option></select></label>
        <select v-if="form === 'sequence'" v-model="sequence" :aria-label="t('actions')">
          <option value="merge">{{ t('merge') }}</option><option value="rebase">{{ t('rebase') }}</option><option value="cherry-pick">{{ t('cherryPick') }}</option><option value="revert">{{ t('revert') }}</option>
        </select>
        <div class="button-row">
          <button type="button" :disabled="working" @click="form = ''">{{ t('cancel') }}</button>
          <template v-if="form === 'sequence'">
            <button type="button" :disabled="working" @click="execute({ kind: 'sequence', operation: sequence, abort: true })">{{ t('abort') }}</button>
            <button type="button" class="primary" :disabled="working" @click="execute({ kind: 'sequence', operation: sequence, abort: false })">{{ t('continue') }}</button>
          </template>
          <button v-else class="primary" :disabled="working">{{ t(form === 'clone' ? 'folder' : 'run') }}</button>
        </div>
      </form>
    </div>
    <div v-if="menu" class="context-menu" role="menu" :style="{ left: menu.x + 'px', top: menu.y + 'px' }">
      <button v-for="item in menu.items" :key="item.label" role="menuitem" @click="item.run()">{{ t(item.label) }}</button>
    </div>
  </div>
</template>
