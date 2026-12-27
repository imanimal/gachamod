# Glossary

The words each translation uses for gachamod's own things, so every screen says the same thing. Add a line when you
pick a word for something new.

## Voice

- zh-CN: 你, not 您. Short and plain, like a normal Windows app. Chinese punctuation (，。：？) in Chinese text, no
  space between Chinese and Latin words is fine either way but be consistent: put a space around Latin words and
  numbers ("已启用 3 个 Mod").
- es: Latin American Spanish, tú. "mod" and "skin" stay as gamers say them (los mods, las skins).
- pt-BR: você. "mod" and "skin" stay (os mods, as skins).
- ru: вы, lowercase. Infinitive or imperative on buttons the way Windows does ("Удалить", "Открыть папку").

- ja: です・ます in full sentences, nouns or dictionary-form verbs on buttons and labels ("インストール", "フォルダーを開く"). No space between Japanese and Latin words or numbers ("MODを3個オンにしました"), 、。and 「」. Katakana words end in ー as Windows writes them (フォルダー, マネージャー). Mods are counted with 個 ("{n}個のMOD"). A place named in a sentence: 「設定 > 外観」. A button or setting named in a line is in 「」. Other games: パニシング：グレイレイヴン, ペルソナ5: The Phantom X, ドールズフロントライン2：エクシリウム, Identity V 第五人格, ステラソラ, アクション対魔忍.
- ko: 합니다체 in full sentences ("설치했습니다"), nouns or -기 on buttons ("설치", "폴더 열기"). Mods are counted with 개 ("모드 {n}개"). After a placeholder, word the line so no particle depends on its last letter, else write both ("{name}을(를)"). A place named in a sentence: '설정 > 모양'. A button or setting named in a line is in ' '. Other games: 퍼니싱: 그레이 레이븐, 페르소나5 더 팬텀 X, 소녀전선2: 망명, 제5인격, 스텔라 소라, 액션 대마인.
- zh-TW: 你, not 您. Taiwan wording, never converted mainland terms (設定, 資料夾, 滑鼠, 螢幕, 網路, 預設 only for "default", 檔案, 程式, 支援, 影片). Full-width punctuation, a space around Latin words and numbers ("已啟用 3 個模組"). A place named in a sentence: 「設定 > 外觀」. A button or setting named in a line is in 「」. Other games: 戰雙帕彌什, 女神異聞錄5：夜幕魅影, 少女前線2：追放, 第五人格, 星塔旅人, Action對魔忍.

## Games

| English | zh-CN | es | pt-BR | ru | ja | ko | zh-TW |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Genshin Impact / Genshin | 原神 / 原神 | Genshin Impact / Genshin | Genshin Impact / Genshin | Genshin Impact / Genshin | 原神 / 原神 | 원신 / 원신 | 原神 / 原神 |
| Honkai: Star Rail / Star Rail | 崩坏：星穹铁道 / 星铁 | Honkai: Star Rail / Star Rail | Honkai: Star Rail / Star Rail | Honkai: Star Rail / Star Rail | 崩壊：スターレイル / スターレイル | 붕괴: 스타레일 / 스타레일 | 崩壞：星穹鐵道 / 星穹鐵道 |
| Zenless Zone Zero / Zenless | 绝区零 / 绝区零 | Zenless Zone Zero / Zenless | Zenless Zone Zero / Zenless | Zenless Zone Zero / Zenless | ゼンレスゾーンゼロ / ゼンゼロ | 젠레스 존 제로 / 젠레스 | 絕區零 / 絕區零 |
| Wuthering Waves | 鸣潮 / 鸣潮 | Wuthering Waves | Wuthering Waves | Wuthering Waves | 鳴潮 / 鳴潮 | 명조: 워더링 웨이브 / 명조 | 鳴潮 / 鳴潮 |
| Honkai Impact 3rd / Honkai Impact | 崩坏3 / 崩坏3 | Honkai Impact 3rd | Honkai Impact 3rd | Honkai Impact 3rd | 崩壊3rd / 崩壊3rd | 붕괴3rd / 붕괴3rd | 崩壞3rd / 崩壞3rd |
| Arknights: Endfield / Endfield | 明日方舟：终末地 / 终末地 | Arknights: Endfield / Endfield | Arknights: Endfield / Endfield | Arknights: Endfield / Endfield | アークナイツ：エンドフィールド / エンドフィールド | 명일방주: 엔드필드 / 엔드필드 | 明日方舟：終末地 / 終末地 |

Other games (Punishing: Gray Raven, Persona 5: The Phantom X, Girls' Frontline 2, Identity V, Stella Sora, Action
Taimanin) keep their English names in es, pt-BR and ru. In zh-CN the official ones are 战双帕弥什, 女神异闻录：夜幕魅影,
少女前线2：追放, 第五人格, 星塔旅人 and Action对魔忍; zh-TW, ja and ko are under Voice. Their short names (PGR, GF2, IDV) are
what players there say: 战双, 少前2; 戰雙, 少前2; パニグレ, ドルフロ2; 퍼니싱, 소녀전선2. P5X stays P5X everywhere. Petit Planet
is 星布谷地 in both Chinese ones. The names live in `crates/gacha-core/src/games.rs`; `scripts/i18n.mjs` counts each.

## What each game calls its characters

| English | zh-CN | es | pt-BR | ru | ja | ko | zh-TW |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Character / Characters | 角色 | Personaje / Personajes | Personagem / Personagens | Персонаж / Персонажи | キャラクター | 캐릭터 | 角色 |
| Agent / Agents (Zenless) | 代理人 | Agente / Agentes | Agente / Agentes | Агент / Агенты | エージェント | 에이전트 | 代理人 |
| Resonator / Resonators (Wuthering Waves) | 共鸣者 | Resonador / Resonadores | Ressonador / Ressonadores | Резонатор / Резонаторы | 共鳴者 | 공명자 | 共鳴者 |
| Valkyrie / Valkyries (Honkai Impact 3rd) | 女武神 | Valquiria / Valquirias | Valquíria / Valquírias | Валькирия / Валькирии | 戦乙女 | 발키리 | 女武神 |
| Operator / Operators (Endfield) | 干员 | Operador / Operadores | Operador / Operadores | Оператор / Операторы | オペレーター | 오퍼레이터 | 幹員 |

## gachamod's things

| English | zh-CN | es | pt-BR | ru | ja | ko | zh-TW |
| --- | --- | --- | --- | --- | --- | --- | --- |
| mod / mods | Mod | mod / mods | mod / mods | мод / моды | MOD | 모드 | 模組 |
| Mods (the page) | Mod | Mods | Mods | Моды | MOD | 모드 | 模組 |
| Home | 首页 | Inicio | Início | Главная | ホーム | 홈 | 首頁 |
| Browse | 浏览 | Explorar | Explorar | Обзор | 探す | 찾아보기 | 瀏覽 |
| Downloads | 下载 | Descargas | Downloads | Загрузки | ダウンロード | 다운로드 | 下載 |
| Profiles / profile | 配置 | Perfiles / perfil | Perfis / perfil | Профили / профиль | プロファイル | 프로필 | 設定檔 |
| Presets / preset (another manager's saved sets of mods) | 预设 | Preajustes / preajuste | Predefinições / predefinição | Пресеты / пресет | プリセット | 프리셋 | 模組組合 |
| Tools | 工具 | Herramientas | Ferramentas | Инструменты | ツール | 도구 | 工具 |
| Settings | 设置 | Configuración | Configurações | Настройки | 設定 | 설정 | 設定 |
| Extensions | 扩展 | Extensiones | Extensões | Расширения | 拡張機能 | 확장 기능 | 擴充功能 |
| turn on / turn off (a mod) | 启用 / 停用 | activar / desactivar | ativar / desativar | включить / выключить | オンにする / オフにする | 켜기 / 끄기 | 啟用 / 停用 |
| install / uninstall | 安装 / 卸载 | instalar / desinstalar | instalar / desinstalar | установить / удалить | インストール / アンインストール | 설치 / 제거 | 安裝 / 解除安裝 |
| remove (a mod, goes to trash) | 移除 | quitar | remover | удалить | 削除 | 삭제 | 移除 |
| trash (gachamod's own) | 垃圾箱 | papelera | lixeira | корзина | ゴミ箱 | 휴지통 | 垃圾桶 |
| Recycle Bin (Windows) | 回收站 | Papelera de reciclaje | Lixeira do Windows | Корзина Windows | Windowsのごみ箱 | Windows 휴지통 | 資源回收筒 |
| Delete for good (skip the Recycle Bin) | 永久删除 | Eliminar para siempre | Excluir de vez | Удалить навсегда | 完全に削除 | 영구 삭제 | 永久刪除 |
| Other managers (other mod managers) | 其他管理器 | Otros gestores | Outros gerenciadores | Другие менеджеры | 他のマネージャー | 다른 매니저 | 其他管理器 |
| Support links (a creator's Patreon, Ko-fi) | 支持链接 | Enlaces de apoyo | Links de apoio | Ссылки поддержки | 支援リンク | 후원 링크 | 贊助連結 |
| Supporters (people who tip gachamod monthly on Ko-fi) | 支持者 | quienes apoyan | apoiadores | спонсоры | 支援者 | 후원자 | 贊助者 |
| Test the in-game menu | 测试游戏内菜单 | Probar el menú en el juego | Testar o menu no jogo | Протестировать внутриигровое меню | ゲーム内メニューを試す | 게임 내 메뉴 테스트 | 測試遊戲內選單 |
| Put back / Remove from list (in the trash) | 恢复 / 从列表中移除 | Restaurar / Quitar de la lista | Restaurar / Tirar da lista | Вернуть / Убрать из списка | 復元 / リストから外す | 복원 / 목록에서 빼기 | 放回 / 從清單中移除 |
| toggles (key-switched options inside a mod) | 切换项 | opciones | opções | переключатели | トグル | 토글 | 切換選項 |
| options (a mod's saved `$var` values) | 选项 | opciones ("opciones y ajustes" when a line names both) | opções | параметры | オプション | 옵션 | 選項 |
| sub-mod / parts | 子 Mod / 部分 | submod / partes | submod / partes | подмод / части | サブMOD / パーツ | 하위 모드 / 파트 | 子模組 / 部件 |
| live skins / Live (tag) | 实时皮肤 / 实时 | skins en vivo / En vivo | skins ao vivo / Ao vivo | переключаемые скины / Переключаемый | ライブスキン / ライブ | 실시간 스킨 / 실시간 | 即時造型 / 即時 |
| key clash | 按键冲突 | choque de teclas | conflito de teclas | пересечение клавиш | キーの重複 | 키 충돌 | 按鍵衝突 |
| push to talk (a key of another app) | 按键说话 | pulsar para hablar | apertar para falar | режим рации | プッシュトゥトーク | 눌러서 말하기 | 按鍵發話 |
| on-screen check | 画面检查 | comprobación en pantalla | verificação de tela | проверка экрана | 画面チェック | 화면 확인 | 畫面檢查 |
| Rescan | 重新扫描 | Volver a escanear | Reescanear | Пересканировать | 再スキャン | 다시 검사 | 重新掃描 |
| Fixes / Try a fix | 修复 / 试着修复 | Arreglos / Probar un arreglo | Correções / Testar correção | Исправления / Попробовать | 修正 / 修正を試す | 수정 / 수정해 보기 | 修復 / 試著修復 |
| Mute / Unmute | 静音 / 取消静音 | Silenciar / Reactivar | Silenciar / Reativar avisos | Заглушить / Вернуть | ミュート / ミュート解除 | 알림 끄기 / 알림 켜기 | 靜音 / 取消靜音 |
| Ignore / Ignored | 忽略 / 已忽略 | Ignorar / Ignorados | Ignorar / Ignorados | Игнорировать / Игнорируемые | 無視 / 無視中 | 무시 / 무시됨 | 忽略 / 已忽略 |
| Hide / Blur / Show (mods for adults) | 隐藏 / 模糊 / 显示 | Ocultar / Difuminar / Mostrar | Ocultar / Desfocar / Mostrar | Скрыть / Размыть / Показать | 隠す / ぼかす / 表示 | 숨기기 / 흐리게 / 표시 | 隱藏 / 模糊 / 顯示 |
| archive (.zip, .7z) | 压缩包 | comprimido | arquivo compactado | архив | 圧縮ファイル | 압축 파일 | 壓縮檔 |
| vanilla (no mod) | 原版 | original | original | стандартный вид | バニラ | 기본 모습 | 原版 |
| account (GameBanana, a game) | 账号 (a Windows account is 帐户) | cuenta | conta | аккаунт | アカウント | 계정 | 帳號 |
| controller | 手柄 | control | controle | геймпад | コントローラー | 컨트롤러 | 手把 |
| anti-cheat | 反作弊 | antitrampas | anti-cheat | античит | アンチチート | 안티치트 | 反作弊 |
| toast | 提示 | aviso | notificação | уведомление | 通知 | 알림 | 通知 |
| skin | 皮肤 | skin | skin | скин | スキン | 스킨 | 造型 |
| creator (a GameBanana member who made a mod) | 作者 | creador | criador | автор | 作者 | 제작자 | 作者 |
| follow / block (a creator) | 关注 / 屏蔽 | seguir / bloquear | seguir / bloquear | подписаться / заблокировать | フォロー / ブロック | 팔로우 / 차단 | 追蹤 / 封鎖 |
| conflict (two mods change the same thing) | 冲突 | conflicto | conflito | конфликт | 競合 | 충돌 | 衝突 |
| fixer (a script that updates mods after a game patch) | 修复工具 | reparador | corretor | исправитель | 修正ツール | 수정 도구 | 修復工具 |
| Licences (of the parts other people made, Settings › About) | 许可证 | Licencias | Licenças | Лицензии | ライセンス | 라이선스 | 授權條款 |
| mod loader | Mod 加载器 | cargador de mods | carregador de mods | загрузчик модов | MODローダー | 모드 로더 | 模組載入器 |
| Mods folder | Mods 文件夹 | carpeta Mods | pasta Mods | папка Mods | Modsフォルダー | Mods 폴더 | Mods 資料夾 |
| hotkey | 快捷键 | atajo | atalho | горячая клавиша | ホットキー | 단축키 | 快速鍵 |
| in-game menu (skin menu over the game) | 游戏内菜单 | menú en el juego | menu no jogo | внутриигровое меню | ゲーム内メニュー | 게임 내 메뉴 | 遊戲內選單 |
| skin menu / Skin menu keys | 皮肤菜单 / 皮肤菜单按键 | menú de skins / Teclas del menú de skins | menu de skins / Teclas do menu de skins | меню скинов / Клавиши меню скинов | スキンメニュー / スキンメニューのキー | 스킨 메뉴 / 스킨 메뉴 키 | 造型選單 / 造型選單按鍵 |
| key list / Key list key | 按键列表 / 按键列表键 | lista de teclas / Tecla de la lista de teclas | lista de teclas / Tecla da lista de teclas | список клавиш / Клавиша списка клавиш | キー一覧 / キー一覧のキー | 키 목록 / 키 목록 키 | 按鍵清單 / 按鍵清單鍵 |
| App shortcuts (gachamod's fixed keys) | 应用快捷键 | Atajos de la app | Atalhos do app | Горячие клавиши приложения | アプリのショートカット | 앱 단축키 | 應用程式快速鍵 |
| mods for adults | 成人 Mod | mods para adultos | mods adultos | моды для взрослых | 成人向けMOD | 성인용 모드 | 成人模組 |
| 1-click install | 一键安装 | instalación con un clic | instalação com um clique | установка в один клик | 1クリックインストール | 원클릭 설치 | 一鍵安裝 |
| Trending (Browse filter) | 热门 | En tendencia | Em alta | В тренде | 急上昇 | 인기 급상승 | 熱門 |
| chatbot / AI helper | 聊天机器人 / AI 助手 | chatbot / asistente de IA | chatbot / assistente de IA | чат-бот / ИИ-помощник | チャットボット / AIアシスタント | 챗봇 / AI 도우미 | 聊天機器人 / AI 助理 |
| theme | 主题 | tema | tema | тема | テーマ | 테마 | 主題 |
| Undo / Redo | 撤销 / 重做 | Deshacer / Rehacer | Desfazer / Refazer | Отменить / Повторить | 元に戻す / やり直す | 실행 취소 / 다시 실행 | 復原 / 重做 |

## Settings and Tools pages

Page names are a word or two (`src/screens/settings/settingsSearch.ts`, `src/screens/tools/toolsSearch.ts`). A line
that sends people to a page uses the page's name exactly as translated here.

| English | zh-CN | es | pt-BR | ru | ja | ko | zh-TW |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Games | 游戏 | Juegos | Jogos | Игры | ゲーム | 게임 | 遊戲 |
| Launch | 启动 | Inicio del juego | Inicialização | Запуск | 起動 | 실행 | 啟動 |
| Mods | Mod | Mods | Mods | Моды | MOD | 모드 | 模組 |
| Creators | 作者 | Creadores | Criadores | Авторы | 作者 | 제작자 | 作者 |
| Hotkeys | 快捷键 | Atajos | Atalhos | Горячие клавиши | ホットキー | 단축키 | 快速鍵 |
| Appearance | 外观 | Apariencia | Aparência | Оформление | 外観 | 모양 | 外觀 |
| Fun | 趣味 | Diversión | Diversão | Развлечения | お楽しみ | 재미 | 趣味 |
| Account | 账号 | Cuenta | Conta | Аккаунт | アカウント | 계정 | 帳號 |
| Feedback | 反馈 | Comentarios | Feedback | Отзывы | フィードバック | 피드백 | 意見回饋 |
| About | 关于 | Acerca de | Sobre | О программе | このアプリについて | 정보 | 關於 |
| Problems (Tools) | 问题 | Problemas | Problemas | Проблемы | 問題 | 문제 | 問題 |
| Conflicts (Tools) | 冲突 | Conflictos | Conflitos | Конфликты | 競合 | 충돌 | 衝突 |
| In-game menu (Tools) | 游戏内菜单 | Menú en el juego | Menu no jogo | Внутриигровое меню | ゲーム内メニュー | 게임 내 메뉴 | 遊戲內選單 |
| Share and import (Tools, was Sharing) | 分享和导入 | Compartir e importar | Compartilhar e importar | Обмен и импорт | 共有とインポート | 공유 및 가져오기 | 分享與匯入 |
| Storage (Tools) | 存储 | Almacenamiento | Armazenamento | Хранилище | ストレージ | 저장 공간 | 儲存空間 |
| Mod makers (Tools) | Mod 制作者 | Creadores de mods | Criadores de mods | Авторам модов | MOD制作者 | 모드 제작자 | 模組製作者 |
| Switch skins in game (panel) | 游戏内切换皮肤 | Cambiar skins en el juego | Trocar skins no jogo | Смена скинов в игре | ゲーム中のスキン切り替え | 게임 중 스킨 전환 | 遊戲內切換造型 |
| Key list in game (panel) | 游戏内按键列表 | Lista de teclas en el juego | Lista de teclas no jogo | Список клавиш в игре | ゲーム内キー一覧 | 게임 내 키 목록 | 遊戲內按鍵清單 |
| Mod maker switches (panel) | Mod 制作者开关 | Opciones para creadores de mods | Opções para criadores de mods | Переключатели для авторов модов | MOD制作者向けスイッチ | 모드 제작자용 스위치 | 模組製作者開關 |
| Tester options | 测试者选项 | Opciones de prueba | Opções de teste | Параметры для тестеров | テスター向けオプション | 테스터 옵션 | 測試者選項 |

A place named in a sentence ("Settings, Appearance", "Mods › Problems"):

- zh-CN: “设置 > 外观”, with corner quotes (none inside parentheses).
- es and pt-BR: the English punctuation, "Configuración, Apariencia", "Mods › Problemas".
- ru: «Настройки > Оформление» in guillemets, "в разделе «Настройки > Оформление»".
- Breadcrumbs ("Settings › {page}") keep ›.

A setting, button or menu entry named in another line uses that label's translation word for word, in quotes in zh-CN
(“”) and ru («»): "Another skin already on", "Hide adult mods from the chatbot", "Use a controller in the menu",
"Not interested", "Show in Browse again", "Put back".

## In-game menu

| English | zh-CN | es | pt-BR | ru | ja | ko | zh-TW |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Over the game / Inside the game | 覆盖在游戏上 / 游戏内绘制 | Sobre el juego / Dentro del juego | Por cima do jogo / Dentro do jogo | Поверх игры / Внутри игры | ゲームの上に表示 / ゲーム内に描画 | 게임 위에 표시 / 게임 안에 그리기 | 覆蓋在遊戲上 / 遊戲內繪製 |
| Menu keys / Keys (tab) | 菜单按键 / 按键 | Teclas del menú / Teclas | Teclas do menu / Teclas | Клавиши меню / Клавиши | メニューのキー / キー | 메뉴 키 / 키 | 選單按鍵 / 按鍵 |
| Has menu (key list badge: the mod shows its own key menu in game) | 有菜单 | Tiene menú | Tem menu | Есть меню | メニューあり | 메뉴 있음 | 有選單 |
| exclusive fullscreen / borderless / windowed | 独占全屏 / 无边框 / 窗口模式 | pantalla completa exclusiva / sin bordes / ventana | tela cheia exclusiva / sem bordas / em janela | эксклюзивный полноэкранный режим / без рамки / оконный режим | 排他的フルスクリーン / ボーダーレス / ウィンドウ | 독점 전체 화면 / 테두리 없음 / 창 모드 | 獨佔全螢幕 / 無邊框 / 視窗模式 |
| D-pad | 十字键 | cruceta | direcional | крестовина | 十字キー | 방향 패드 | 十字鍵 |
| choose / show / open / switch / close (key hints in the menu the game draws, one lowercase word each) | 选择 / 显示 / 打开 / 切换 / 关闭 | elegir / mostrar / abrir / cambiar / cerrar | escolher / mostrar / abrir / trocar / fechar | выбрать / показать / открыть / сменить / закрыть | 選択 / 表示 / 開く / 切り替え / 閉じる | 선택 / 표시 / 열기 / 전환 / 닫기 | 選擇 / 顯示 / 開啟 / 切換 / 關閉 |

pt-BR says "Por cima do jogo", not "Sobre o jogo", because About is "Sobre".

## Browse and characters

| English | zh-CN | es | pt-BR | ru | ja | ko | zh-TW |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Not interested / Show in Browse again | 不感兴趣 / 在浏览中重新显示 | No me interesa / Mostrar de nuevo en Explorar | Sem interesse / Mostrar no Explorar de novo | Не интересует / Снова показывать в Обзоре | 興味なし / 「探す」にまた表示 | 관심 없음 / 찾아보기에 다시 표시 | 不感興趣 / 在「瀏覽」中重新顯示 |
| Favourite / Prioritize (a creator) | 收藏 / 优先显示 | Favorito / Dar prioridad | Favorito / Priorizar | Избранное / Дать приоритет | お気に入り / 優先する | 즐겨찾기 / 우선 표시 | 收藏 / 優先顯示 |
| Surprise me / For you | 随便看看 / 为你推荐 | Sorpréndeme / Para ti | Me surpreenda / Para você | Удиви меня / Для вас | おまかせ / おすすめ | 아무거나 / 추천 | 隨便看看 / 為你推薦 |
| like / thanks / subscribe (GameBanana) | 点赞 / 感谢 / 订阅 | me gusta / agradecimiento / suscribirse | curtir / agradecer / inscrever-se | лайк / спасибо / подписка | いいね / 感謝 / 登録 | 좋아요 / 감사 / 구독 | 按讚 / 感謝 / 訂閱 |
| preview (picture) | 预览 | vista previa | prévia | превью | プレビュー | 미리보기 | 預覽 |
| Owned (characters) / roster | 已拥有 / 角色名单 | Obtenidos / lista | Obtidos / elenco | Есть у меня / список | 所持 / キャラ一覧 | 보유 / 캐릭터 목록 | 已擁有 / 角色名單 |
| outfit / Shuffle outfits / Wear | 服装 / 随机换装 / 穿上 | atuendo / Mezclar atuendos / Vestir | roupa / Embaralhar roupas / Vestir | наряд / Перемешать наряды / Надеть | 衣装 / 衣装をシャッフル / 着せる | 의상 / 의상 섞기 / 입히기 | 服裝 / 隨機換裝 / 穿上 |
| Construct / Doll / Trekker (other games' characters) | 构造体 / 人形 / 旅人 | constructo / muñeca / trekker | construto / boneca / trekker | конструкт / кукла / странник | 構造体 / 人形 / 巡遊者 | 구조체 / 인형 / 여행가 | 構造體 / 人形 / 旅人 |

## Look and fun

| English | zh-CN | es | pt-BR | ru | ja | ko | zh-TW |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Accent | 强调色 | Color de acento | Destaque | Акцент | アクセント | 강조 색 | 強調色 |
| Accent colour | 强调色 | Color de acento | Cor de destaque | Цвет акцента | アクセントカラー | 강조 색 | 強調色 |
| Hue / Saturation / Lightness (colour picker) | 色相 / 饱和度 / 亮度 | Tono / Saturación / Luminosidad | Matiz / Saturação / Luminosidade | Оттенок / Насыщенность / Яркость | 色相 / 彩度 / 明度 | 색상 / 채도 / 밝기 | 色相 / 飽和度 / 亮度 |
| Chill mode | 随性模式 | Modo relajado | Modo tranquilo | Расслабленный режим | まったりモード | 여유 모드 | 悠閒模式 |
| Seasonal touches | 节日装饰 | Detalles de temporada | Toques sazonais | Сезонные украшения | 季節の飾り | 계절 장식 | 節慶裝飾 |
| pull (the random-mod button) | 抽卡 | tirada | Girar / giro | крутка | ガチャ | 뽑기 | 抽卡 |
| Wish / Warp / Signal Search / Convene / Headhunt / Supply | 祈愿 / 跃迁 / 调频 / 唤取 / 寻访 / 补给 | Gachapón / Salto / Búsqueda de señal / Convocatoria / Reclutamiento / Suministro | Oração / Salto / Busca de Sinal / Convocação / Recrutamento / Suprimento | Молитва / Прыжок / Поиск сигнала / Созыв / Поиск кадров / Снабжение | 祈願 / 跳躍 / 変調 / 集音 / スカウト / 補給 | 기원 / 워프 / 변조 / 튜닝 / 헤드헌팅 / 보급 | 祈願 / 躍遷 / 調頻 / 喚取 / 尋訪 / 補給 |

XXMI Launcher's own setting names (Injection mode, Direct, Hook, Inject libraries, Unsafe Mode) stay in English in
every language, since XXMI Launcher shows them that way. "Illegal tool detected" stays in English in es, pt-BR and
ru because it is the game's own message; zh-CN uses 检测到非法工具.

Product names stay as they are in every language: gachamod, GameBanana, XXMI Launcher, 3DMigoto, GIMI, SRMI, ZZMI,
WWMI, HIMI, EFMI, IMM, ReShade, Windows.
