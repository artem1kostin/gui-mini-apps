// «Мост» между процессом рендерера и главным процессом.
// Благодаря contextIsolation страница видит только то, что мы явно
// экспортировали сюда, — а не весь API Node.js. Это современный
// безопасный подход Electron (см. официальный security checklist).

const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('tasksApi', {
  // Возвращает промис — ровно как ipcRenderer.invoke.
  load: () => ipcRenderer.invoke('tasks:load'),
  save: (tasks) => ipcRenderer.invoke('tasks:save', tasks),
});
