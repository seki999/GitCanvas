<script setup lang="ts" generic="T">
import { computed, onUnmounted, ref, useTemplateRef, watch } from 'vue'

const props = defineProps<{ rows: readonly T[]; rowHeight: number; resetKey?: string; columns?: number }>()
defineSlots<{ default(props: { row: T; index: number }): unknown }>()
const container = useTemplateRef<HTMLDivElement>('container')
const offset = ref(0)
const height = ref(200)
const start = computed(() => Math.max(0, Math.floor(offset.value / props.rowHeight) - 8))
const visible = computed(() => props.rows.slice(start.value, start.value + Math.ceil(height.value / props.rowHeight) + 17))
const observer = new ResizeObserver(([entry]) => { height.value = entry.contentRect.height })

watch(container, element => {
  observer.disconnect()
  if (element) observer.observe(element)
})
watch(() => props.resetKey, () => {
  if (container.value) container.value.scrollTop = 0
})
onUnmounted(() => observer.disconnect())
</script>

<template>
  <div ref="container" class="scroll" @scroll="offset = ($event.target as HTMLElement).scrollTop">
    <div class="virtual" :style="{ height: rows.length * rowHeight + 'px', minWidth: columns ? columns + 'ch' : undefined }">
      <div v-for="(row, index) in visible" :key="start + index" class="virtual-item"
        :style="{ top: (start + index) * rowHeight + 'px', height: rowHeight + 'px' }">
        <slot :row="row" :index="start + index" />
      </div>
    </div>
  </div>
</template>
