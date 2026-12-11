import { describe, expect, it } from 'vitest'
import { type KeyLike, messageKey } from './messageKeys'

const key = (over: Partial<KeyLike>): KeyLike => ({
  key: 'Enter',
  shiftKey: false,
  metaKey: false,
  ctrlKey: false,
  altKey: false,
  isComposing: false,
  keyCode: 13,
  ...over,
})

describe('message keys', () => {
  it('plain_enter_sends', () => {
    expect(messageKey(key({}))).toBe('send')
  })

  it('modified_enter_is_a_new_line', () => {
    expect(messageKey(key({ shiftKey: true }))).toBe('newline')
    expect(messageKey(key({ metaKey: true }))).toBe('newline')
    expect(messageKey(key({ ctrlKey: true }))).toBe('newline')
    expect(messageKey(key({ altKey: true }))).toBe('newline')
  })

  it('composing_enter_is_left_alone', () => {
    expect(messageKey(key({ isComposing: true }))).toBe('default')
    expect(messageKey(key({ keyCode: 229 }))).toBe('default')
    expect(messageKey(key({ isComposing: true, shiftKey: true }))).toBe('default')
  })

  it('other_keys_are_left_alone', () => {
    expect(messageKey(key({ key: 'a', keyCode: 65 }))).toBe('default')
    expect(messageKey(key({ key: 'Tab', keyCode: 9 }))).toBe('default')
  })
})
