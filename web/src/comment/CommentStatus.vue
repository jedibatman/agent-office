<script setup lang="ts">
import { ref } from 'vue'

// What screen readers hear about comments (add-comment-popover D29): one
// visually hidden polite status, always in the page, whose text changes only
// when the person's own action does something they can't see: "Comment
// available" when the Comment control appears, "Comment sent" when a comment
// or a card reply is handed to the outbox. Agent events say nothing here; the
// reply pill's status already does.

const said = ref('')

/** Says `text`; the same words again are read again, told apart by a no-break space. */
function say(text: string): void {
  said.value = said.value === text ? `${text} ` : text
}

defineExpose({ say })
</script>

<template>
  <p class="comment-status sr-only" role="status" aria-live="polite">{{ said }}</p>
</template>
