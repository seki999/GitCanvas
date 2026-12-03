import type { Commit } from './model'
export interface Edge { from: number; to: number; color: number; upper: boolean }
export interface GraphRow { node: number; color: number; edges: Edge[] }
const palette = ['#67d7b4', '#f2ad63', '#8bb1ff', '#e28ec6', '#a8ce76', '#c6a8fa']
export const laneColor = (color: number) => palette[color % palette.length]
const gap = 15
export const laneX = (index: number) => 12 + index * gap
export function edgePath(edge: Edge) {
  const from = laneX(edge.from)
  const to = laneX(edge.to)
  return edge.upper
    ? `M ${from} 0 V 18`
    : `M ${from} 18 C ${from} 28 ${to} 26 ${to} 36`
}

export function buildGraph(commits: Commit[]): GraphRow[] {
  let lanes: { id: string; color: number }[] = []
  let color = 0
  return commits.map(commit => {
    const incoming = [...lanes]
    let node = lanes.findIndex(lane => lane.id === commit.id)
    if (node < 0) {
      node = lanes.length
      lanes.push({ id: commit.id, color: color++ })
    }
    const current = lanes[node]
    const next = lanes.filter(lane => lane.id !== commit.id)
    const parents = [...new Set(commit.parents)]
    let insert = node
    for (const [index, id] of parents.entries()) {
      if (next.some(lane => lane.id === id)) continue
      next.splice(insert, 0, { id, color: index === 0 ? current.color : color++ })
      insert++
    }
    const edges: Edge[] = incoming.map((lane, index) => ({
      from: index, to: index, color: lane.color, upper: true,
    }))
    for (const [index, lane] of incoming.entries()) {
      if (lane.id === commit.id) continue
      edges.push({ from: index, to: next.findIndex(item => item.id === lane.id), color: lane.color, upper: false })
    }
    for (const id of parents) {
      const to = next.findIndex(lane => lane.id === id)
      edges.push({ from: node, to, color: next[to].color, upper: false })
    }
    lanes = next
    return { node, color: current.color, edges }
  })
}
