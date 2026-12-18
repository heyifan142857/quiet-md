# Inkfold

Inkfold 是面向 Linux 桌面的离线 Markdown 笔记本，适用于中文长文写作、技术文档编写和个人知识整理。项目基于 [Quiet](https://github.com/s1dashu/quiet-md) 独立维护，使用 Rust 和 GPUI 构建，默认启用原生 Vim 编辑模式。

[下载发行版](https://github.com/heyifan142857/quiet-md/tree/downloads/inkfold-0.2.12) · [使用说明](README.zh-CN.md) · [Vim 快捷键](docs/VIM.md) · [架构说明](docs/ARCHITECTURE.md)

## 项目定位

本仓库专注于本地文本写作。笔记保存在普通文件夹中，可以使用其他编辑器、版本控制工具或备份软件直接管理。应用无需账号，不集成 AI 服务、云同步、遥测或在线更新。画板、数据库和附件管理不在本项目的维护范围内。

- **文档编辑**　支持标题大纲、列表、代码块、普通表格和数学公式，可通过 [CSS 主题](docs/THEMES.md) 调整排版。
- **笔记管理**　支持文件夹、标签页、全文搜索、双向链接和本地历史版本。
- **长文写作**　较大的文档在后台解析，编辑器按可视区域渲染。已用 1 至 10 MiB 的中文测试稿验证打开、编辑和保存。
- **键盘操作**　内置 Vim 移动、文本对象、可视选择、搜索和替换。支持 `:w`、`:q`、`:wq`、`:x`、`:s` 和 `:%s` 等命令。

## 中文输入与 Vim

Inkfold 针对 **IBus + Rime** 调整了 X11 输入焦点和 Vim 按键处理。普通模式下可直接使用移动和编辑命令，按 `i` 进入插入模式后可用中文输入法选词，按 `Esc` 返回普通模式。按 `Ctrl+Shift+J` 可切换 Vim 模式。

IBus 和 Rime 均为可选组件。中文上屏、模式切换和保存已在 X11 环境中验证。应用也支持 Wayland，原生 Wayland 下的输入法行为尚未完成实机验证。

## 安装

从 [下载分支](https://github.com/heyifan142857/quiet-md/tree/downloads/inkfold-0.2.12) 下载适用于本机的安装包及对应的 `.sha256` 文件。当前发布架构为 x86_64（amd64）。在下载目录中执行相应命令。

| Inkfold 0.2.12 | 安装包 | 校验文件 |
| --- | --- | --- |
| Debian / Ubuntu | [DEB · amd64](https://raw.githubusercontent.com/heyifan142857/quiet-md/d7a51494603657f2d96def7926dffc73f8c8fee5/inkfold_0.2.12-1_amd64.deb) | [SHA256](https://raw.githubusercontent.com/heyifan142857/quiet-md/d7a51494603657f2d96def7926dffc73f8c8fee5/inkfold_0.2.12-1_amd64.deb.sha256) |
| Fedora 45 | [RPM · x86_64](https://raw.githubusercontent.com/heyifan142857/quiet-md/d7a51494603657f2d96def7926dffc73f8c8fee5/inkfold-0.2.12-1.fc45.x86_64.rpm) | [SHA256](https://raw.githubusercontent.com/heyifan142857/quiet-md/d7a51494603657f2d96def7926dffc73f8c8fee5/inkfold-0.2.12-1.fc45.x86_64.rpm.sha256) |

### Debian 12 / Ubuntu 24.04 及兼容系统

```sh
sha256sum -c inkfold_*.deb.sha256
sudo apt install ./inkfold_*_amd64.deb
```

### Fedora 45

```sh
sha256sum -c inkfold-*.rpm.sha256
sudo dnf install ./inkfold-*.x86_64.rpm
```

安装包未签名。SHA256 校验用于检查文件完整性。安装后可从应用菜单启动，或运行 `inkfold "笔记.md"` 直接打开文件。

## 数据位置

| 内容 | 默认位置 |
| --- | --- |
| 笔记 | 系统文档目录下的 `Inkfold/` |
| 索引与历史版本 | 各笔记库内的 `.inkfold/` |
| 应用配置 | `~/.config/inkfold/` |
| 应用数据 | `~/.local/share/inkfold/` |

Inkfold 使用独立的配置和笔记目录，不会自动接管原版 Quiet 的笔记库。直接打开已有 Markdown 文件时，修改会写回原文件。

## 构建与许可

[使用说明](README.zh-CN.md) 提供构建和打包步骤。项目沿用 [MIT 许可](LICENSE)，第三方代码、字体和图标的授权范围见 [第三方声明](THIRD_PARTY.md)。
