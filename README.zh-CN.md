# Inkfold 使用说明

Inkfold 是基于 Quiet 的个人版离线 Markdown 笔记本，面向 Linux x86_64，支持 Wayland 和 X11。文件夹、全文搜索、双链、标题大纲、历史版本、普通表格、代码和公式均在本地工作。应用没有 AI、云同步、遥测或在线更新服务。

## 安装

从 [发行页面](https://github.com/heyifan142857/quiet-md/tree/downloads/inkfold-0.2.12) 下载系统对应的安装包和校验文件，在下载目录中执行相应命令。

**Debian / Ubuntu**

```sh
sha256sum -c inkfold_*.deb.sha256
sudo apt install ./inkfold_*_amd64.deb
```

**Fedora**

```sh
sha256sum -c inkfold-*.rpm.sha256
sudo dnf install ./inkfold-*.x86_64.rpm
```

安装包未签名。请核对文件摘要并确认下载来源。

## 写作

- 从应用菜单启动 Inkfold，或运行 `inkfold "文件名.md"`。默认笔记位于系统文档目录下的 `Inkfold`。
- 按 `Ctrl+O` 打开已有文件并原地编辑。添加文件夹后会在其中创建隐藏的 `.inkfold` 目录，保存索引、历史等数据。支持 `.md`、`.markdown`、`.mdown`、`.mdx`。MDX 作为 Markdown 文本处理。
- 默认进入 Vim 普通模式。按 `i` 开始写作，按 `Esc` 回到普通模式。按 `Ctrl+Shift+J` 可切换 Vim。使用 IBus Rime 时，请先在系统里启用输入法，在插入模式选词上屏。
- 编辑后自动保存，也可按 `Ctrl+S` 或执行 `:w`。外部修改冲突或写入失败时，保留当前窗口并先处理提示。
- 纯文本笔记中的图片引用保留为 Markdown，应用不会下载远程图片。其他格式的文件不进入笔记列表。备份时请一并保留隐藏的 `.inkfold`。
- 配置和应用数据默认位于 `~/.config/inkfold` 和 `~/.local/share/inkfold`。不会自动接管原版 Quiet 笔记库。

完整按键说明见 [Vim 快捷键](docs/VIM.md)。安装后两个文件均位于 `/usr/share/doc/inkfold/`。

## 从源码构建

先安装 rustup。首次构建需要下载仓库指定的 Rust 工具链与依赖。请在仓库根目录执行对应平台的命令。

**Fedora**

```sh
scripts/linux-deps.sh
scripts/package-rpm.sh
```

**Debian / Ubuntu**

```sh
sudo apt install build-essential clang cmake pkg-config libfontconfig1-dev libfreetype-dev \
    libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-dev \
    libssl-dev libvulkan1 desktop-file-utils dpkg-dev
scripts/package-deb.sh
```

两种安装包及其 SHA256 校验文件均输出到 `dist/linux/`。运行 `scripts/check.sh` 可在隔离目录中执行测试。
