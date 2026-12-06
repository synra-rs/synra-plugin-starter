import { expect, it } from 'vitest'
import { effectScope, nextTick, reactive } from 'vue'
import { hostWith } from '../test/host'
import { useDemoAction } from './demo'

it('discards a late remote result when a different computer has been selected', async () => {
  const scope = effectScope()
  try {
    const host = hostWith(async () => undefined)
    let resolveResponse!: (value: unknown) => void
    let reportPolled!: () => void
    const response = new Promise<unknown>((resolve) => {
      resolveResponse = resolve
    })
    const polled = new Promise<void>((resolve) => {
      reportPolled = resolve
    })
    host.self.invoke = async <Args, Result>(action: string, args?: Args): Promise<Result> => {
      const requestId = (args as { requestId: string }).requestId
      if (action !== 'starter.response-poll')
        return { requestId } as Result
      reportPolled()
      return await response as Result
    }
    const target = reactive({ host, targetId: 'first', targetOnline: true })
    const action = scope.run(() => useDemoAction(target, 'starter.apps-list'))!
    const completed: unknown[] = []
    const previous = action.run(() => ({}), (value) => {
      completed.push(value)
    })
    await polled
    expect(action.state.value.status).toBe('queued')
    target.targetId = 'second'
    await nextTick()
    resolveResponse({ requestId: host.requestId(), status: 'ok', value: 'old result' })
    await previous
    expect(completed).toEqual([])
    expect(action.state.value.status).toBe('idle')
    expect(action.busy.value).toBe(false)
  }
  finally {
    scope.stop()
  }
})
