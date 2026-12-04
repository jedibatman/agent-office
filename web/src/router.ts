import { createRouter, createWebHistory, type Router } from 'vue-router'
import PageList from './views/PageList.vue'
import PageView from './views/PageView.vue'
import Settings from './views/Settings.vue'
import Waiting from './views/Waiting.vue'

/** The routes. Made after any `#pair=` fragment is gone, so the router never records it. */
export function makeRouter(): Router {
  return createRouter({
    history: createWebHistory(),
    routes: [
      { path: '/', name: 'list', component: PageList },
      { path: '/waiting', name: 'waiting', component: Waiting },
      { path: '/pages/:id', name: 'page', component: PageView },
      { path: '/settings', name: 'settings', component: Settings },
      { path: '/:rest(.*)*', redirect: '/' },
    ],
  })
}
