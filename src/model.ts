import { invoke } from '@tauri-apps/api/core'
import { defineStore } from 'pinia'

export interface Commit {
  id: string
  parents: string[]
  refs: string
  author: string
  date: string
  subject: string
}
export interface FileStatus {
  path: string
  original: string | null
  index: string
  worktree: string
  conflict: boolean
}
export interface Status { branch: string; files: FileStatus[] }
export type Request = Record<string, unknown> & { kind: string }
export const read = <T>(repo: string, request: Request) => invoke<T>('read_repo', { repo, request })
export const mutate = (repo: string, action: Request, language: string) =>
  invoke<void>('mutate_repo', { repo, action, language })
export const openRepo = (path: string, mode: Request, language: string) =>
  invoke<string>('open_repo', { path, mode, language })

function recentPaths(): string[] {
  try {
    const parsed: unknown = JSON.parse(localStorage.getItem('gitcanvas.recent') ?? '[]')
    return Array.isArray(parsed) ? parsed.filter((item): item is string => typeof item === 'string') : []
  } catch {
    return []
  }
}

export const useWorkspace = defineStore('workspace', {
  state: () => ({
    active: '',
    tabs: [] as string[],
    recent: recentPaths(),
    language: localStorage.getItem('gitcanvas.language') || (navigator.language.startsWith('ja') ? 'ja' : navigator.language.startsWith('zh') ? 'zh' : 'en'),
    theme: localStorage.getItem('gitcanvas.theme') === 'light' ? 'light' : 'dark',
    log: [] as { action: string; result: string; at: number }[],
  }),
  actions: {
    open(path: string) {
      if (!this.tabs.includes(path)) this.tabs.push(path)
      this.recent = [path, ...this.recent.filter(item => item !== path)].slice(0, 15)
      localStorage.setItem('gitcanvas.recent', JSON.stringify(this.recent))
      this.active = path
    },
    close(path: string) {
      const index = this.tabs.indexOf(path)
      if (index < 0) return
      this.tabs.splice(index, 1)
      if (this.active === path) this.active = this.tabs[Math.min(index, this.tabs.length - 1)] ?? ''
    },
    record(action: string, result: string) {
      this.log.unshift({ action, result, at: Date.now() })
      if (this.log.length > 100) this.log.pop()
    },
  },
})
