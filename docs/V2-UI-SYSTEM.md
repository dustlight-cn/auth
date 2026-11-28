# 控制台 UI 框架（设计系统）

> 上一版的问题是"哪页不好看改哪页"：19 个文件里散着 **158 处 inline style**、各写各的
> 边距，改一处崩一处。这一版改成框架化：**令牌 → 原语 → 页面 → 门禁**，页面不再自己做
> 间距决策。

## 1. 分层

```
styles/app.css        设计令牌 + 布局原语 + 组件样式（唯一的样式出口）
components/*.vue      结构原语：AppPage / SectionCard / InfoRow / EmptyState / SegmentedControl / OrgHeader
pages/*.vue           只写业务结构，不写 margin / padding / 尺寸
scripts/style-guard.mjs  构建门禁：出现 inline style 直接失败
```

## 2. 间距标尺（唯一的数字来源）

| 令牌 | 值 | 用途 |
| --- | --- | --- |
| `--sp-1` | 4px | 图标与文字、chip 内部 |
| `--sp-2` | 8px | 按钮组、行内元素 |
| `--sp-3` | 12px | 行内 padding、字段标签到输入框 |
| `--sp-4` | 16px | 卡片内小节、表单字段间距 |
| `--sp-5` | 24px | **页面留白、卡片 padding、卡片之间** |
| `--sp-6` | 32px | 区块分隔 |
| `--sp-7` | 40px | 控制件高度、图标容器 |
| `--sp-8` | 48px | 大图标、移动端页面留白 |
| `--sp-9` | 64px | 顶栏高度、空状态图标 |

语义变量（页面只能通过这些间接取值）：

```
--page-pad-x / --page-pad-y     页面留白（24 / 移动端 16）
--section-gap                   卡片之间 24
--card-pad-x / --card-pad-y     卡片内 24（移动端 16）
--row-pad-y / --row-gap         行 12 / 16
--control-h / --control-h-sm    控件高度 40 / 32
```

## 3. 版式契约

- 页面只有一个 `h1`（`AppPage` 的 title，28/400），小节用 `h2`（`SectionCard` 的 title，16/500）；
- 页面结构固定：`页面标题区 → 卡片（24px 间距）`，卡片内：`头（标题+说明）→ 内容 → 底部操作`；
- 行：`图标 24px / 文本 / 右侧操作`，行高 12+12，hover 整行变色（负 margin 让 hover 铺满卡片宽度）；
- 表单：标签在上（12/500）、控件 40px、说明 12px；弹窗宽度三档：`dialog--sm 380` / `dialog 440` / `dialog--wide 560`；
- 颜色只允许品牌蓝 + 中性灰 + 三个语义色（成功/警告/危险）。

## 4. 原语 API

```vue
<AppPage title subtitle>            <!-- 页面骨架 + 标题区（actions 插槽放主按钮） -->
<SectionCard title description danger flush>
  <InfoRow icon label value clickable @click>   <!-- 图标-标签-值-操作 -->
    <template #action>…</template>
  </InfoRow>
  <EmptyState icon title text>      <!-- 空状态（action 插槽） -->
  <template #footer>…</template>
</SectionCard>
```

布局工具：`.stack`（24 间距）/ `.stack--tight`（12）/ `.form`（16，弹窗表单）/ `.cluster`（横向 8）/ `.split`（两端对齐）/ `.grow`。

## 5. 门禁

`scripts/style-guard.mjs` 扫描 `src/**/*.vue`，发现 `style="` 或 `:style="` 就让构建失败：

```
$ npm run build
style guard: ok (no inline styles)
```

`package.json` 里 `build` = `npm run lint:styles && vite build`，CI 的 `test:web` 也会跑它。

## 6. 迁移结果

| 指标 | 之前 | 现在 |
| --- | --- | --- |
| inline style 数量 | 158 | **0** |
| 各文件自定义边距 | 19 个文件 | 0（全部来自令牌） |
| 页面骨架实现 | 每页自己写 page-head | `AppPage` 统一 |
| 卡片实现 | `.card` + 内联 padding 混用 | `SectionCard` 统一 |
| 行实现 | 6 种变体 | `InfoRow` + `.row` 两种 |
| 弹窗宽度 | 各写各的 | 三档令牌 |

## 7. 验证

- 1440×960 截图逐页核对：登录、个人信息、安全、组织和应用、应用、成员、设置、
  我的授权、用户管理、审计、平台设置、API 文档；
- 移动端 390×844：侧栏进抽屉，卡片单列，页面留白自动降到 16；
- 弹窗实测 560px（`dialog--wide`），头/体/底 padding 24 一致；
- 所有 API 用例仍全绿（smoke 40 / OIDC 36 / admin 20 / settings 16）。