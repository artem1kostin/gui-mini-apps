// Главный процесс Electron — «мозг» приложения: создаёт окна и работает
// с файловой системой. Рендерер (index.html + renderer.js) живёт в
// отдельном процессе и для безопасности не имеет прямого доступа к Node.js.

const { app, BrowserWindow, ipcMain } = require('electron');
const path = require('node:path');
const fs = require('node:fs/promises');

// Где хранить список задач: папка данных приложения пользователя.
// Windows:  C:\Users\<имя>\AppData\Roaming\electron-demo\tasks.json
// Linux:    ~/.config/electron-demo/tasks.json
// macOS:    ~/Library/Application Support/electron-demo/tasks.json
const dataFile = () => path.join(app.getPath('userData'), 'tasks.json');

async function loadTasks() {
  try {
    return JSON.parse(await fs.readFile(dataFile(), 'utf8'));
  } catch {
    return []; // файла ещё нет или он повреждён — список пуст
  }
}

async function saveTasks(tasks) {
  await fs.writeFile(dataFile(), JSON.stringify(tasks, null, 2), 'utf8');
}

function createWindow() {
  const win = new BrowserWindow({
    width: 760,
    height: 560,
    webPreferences: {
      // Единственный «мост» между рендерером и главным процессом — см. preload.js.
      // nodeIntegration намеренно выключен: странице не нужна вся мощь Node.js.
      preload: path.join(__dirname, 'preload.js'),
      contextIsolation: true,
    },
  });

  win.loadFile(path.join(__dirname, 'index.html'));
}

// IPC: рендерер вызывает ipcRenderer.invoke('tasks:load') — и обработчик
// ниже в главном процессе отвечает ему промисом.
ipcMain.handle('tasks:load', () => loadTasks());
ipcMain.handle('tasks:save', (_event, tasks) => saveTasks(tasks));

app.whenReady().then(() => {
  createWindow();

  // На macOS приложение обычно живёт до нажатия Cmd+Q,
  // на Windows/Linux — завершается с закрытием последнего окна.
  app.on('activate', () => {
    if (BrowserWindow.getAllWindows().length === 0) createWindow();
  });
});

app.on('window-all-closed', () => {
  if (process.platform !== 'darwin') app.quit();
});
