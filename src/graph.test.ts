import { describe, expect, it } from 'vitest'
import { buildGraph } from './graph'
import type { Commit } from './model'

function row(id: string, ...parents: string[]): Commit {
  return { id, parents, refs: '', author: '', date: '', subject: '' }
}

describe('commit graph', () => {
  it('continues the main lane and closes at the root', () => {
    const graph = buildGraph([row('latest', 'root'), row('root')])
    expect(graph.map(item => item.node)).toEqual([0, 0])
    expect(graph[0].edges).toEqual([{ from: 0, to: 0, color: 0, upper: false }])
    expect(graph[1].edges.every(edge => edge.upper)).toBe(true)
  })

  it('fans out a merge and connects an existing shared ancestor', () => {
    const graph = buildGraph([row('merge', 'main', 'feature'), row('main', 'root'), row('feature', 'root'), row('root')])
    expect(graph[0].edges.map(edge => edge.to)).toEqual([0, 1])
    expect(graph[2].node).toBe(1)
    expect(graph[2].edges).toContainEqual({ from: 1, to: 0, color: 0, upper: false })
  })

  it('keeps independent refs on separate live lanes across a page boundary', () => {
    const firstPage = [row('x', 'root-x'), row('y', 'root-y')]
    const prefix = buildGraph(firstPage)
    const complete = buildGraph([...firstPage, row('root-x'), row('root-y')])
    expect(complete.slice(0, 2)).toEqual(prefix)
    expect(complete[2].edges).toContainEqual({ from: 1, to: 0, color: 1, upper: false })
  })
})
