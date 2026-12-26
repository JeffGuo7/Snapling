#!/usr/bin/env python3
"""Build one data-only Snapling plugin. Requires Python 3.10+, no extra packages."""

import argparse
import json
import re
import sys
import tempfile
from pathlib import Path
from urllib.parse import quote, unquote_to_bytes

LIMIT = 32 * 1024
ICONS = "calculator units notes ocr picker package text code spark link transfer".split()
RESERVED = set("""
翻译 fy fanyi translate translation 英汉 中英互译
截图 jt jietu screenshot capture snip 截屏 截图翻译 截屏翻译 ocr
计算器 计算 jsq calc calculator 单位换算 换算 dw 换单位 unit units
速记 便笺 便签 笔记 sj note notes 提取文字 文字识别 提取 tq extract
屏幕取色 颜色拾取 取色 qs picker color
插件 插件管理 导入插件 插件中心 plugin plugins import 设置 settings 模型 模型设置
服务商 密钥 model 截图识别 唤醒 快捷键 鼠标中键 中键 hotkey 唤醒与快捷键
退出 退出轻划 翻译这段文字 开机自启
""".split())
FORBIDDEN = re.compile(
    r"[\x00-\x08\x0b\x0c\x0e-\x1f\x7f-\x9f\u061c\u200b-\u200f"
    r"\u2028-\u202e\u2066-\u2069\ud800-\udfff\ufeff]"
)


def require(condition, message):
    if not condition:
        raise ValueError(message)


def unique(pairs):
    obj = {}
    for key, value in pairs:
        require(key not in obj, f"JSON 键重复 {key!r}")
        obj[key] = value
    return obj


def invalid_number(token):
    raise ValueError(f"无效 JSON 数值 {token}")


def fields(obj, names, where):
    require(isinstance(obj, dict), f"{where} 需为 JSON 对象")
    extra = obj.keys() - set(names.split())
    if extra:
        raise ValueError(f"{where} 不支持字段 {min(extra)!r}")


def text(value, key, minimum, maximum, *, label=False):
    require(isinstance(value, str) and minimum <= len(value) <= maximum,
            f"{key} 需要 {minimum} 至 {maximum} 个字符")
    require(not FORBIDDEN.search(value), f"{key} 有无效字符、控制符或隐藏方向符")
    if label:
        require(value.strip() == value and not re.search(r"[\r\n\t]", value),
                f"{key} 需为单行文字，首尾不留空白")
    return value


def url_decode(value):
    require(not re.search(r"%(?![0-9a-fA-F]{2})", value), "百分号后需要两位十六进制数字")
    return unquote_to_bytes(value).decode("utf-8")


def json_integer(token):
    # serde_json keeps signed i64 and unsigned u64 integers, including -0 as -0.0.
    if token != "-0" and len(token) <= 20:
        value = int(token)
        if -(2**63) <= value < 2**64:
            return value
    return float(token)


def json_step(value, pretty):
    obj = json.loads(value, parse_int=json_integer, parse_constant=invalid_number,
                     object_pairs_hook=unique)
    encoder = json.JSONEncoder(ensure_ascii=False, allow_nan=False, sort_keys=True,
                               indent=2 if pretty else None,
                               separators=(",", ": " if pretty else ":"))
    chunks = []
    size = depth = 0
    for part in encoder.iterencode(obj):
        # Only unquoted tokens need normalization. Never rewrite digits inside a string.
        if '"' not in part:
            depth += part.count("[") + part.count("{") - part.count("]") - part.count("}")
            require(depth < 128, "JSON 嵌套过深")
            if "e-0" in part:
                part = re.sub(r"([0-9])(?:\.([0-9]+))?e-05",
                              lambda m: "0.0000" + m[1] + (m[2] or ""), part)
                part = part.replace("e-0", "e-")
        size += len(part)
        require(size <= 16384, "JSON 格式化结果过长")
        chunks.append(part)
    return "".join(chunks)


OPERATIONS = {
    "trim": str.strip,
    "upper": str.upper,
    "lower": str.lower,
    "squeeze": lambda s: " ".join(s.split()),
    "nospace": lambda s: "".join(s.split()),
    "reverse": lambda s: s[::-1],
    "count": lambda s: str(len(s)),
    "url_encode": lambda s: quote(s, safe=""),
    "url_decode": url_decode,
    "json_format": lambda s: json_step(s, True),
    "json_minify": lambda s: json_step(s, False),
}


def step(item, index):
    key = f"steps[{index}]"
    if isinstance(item, str) and item in OPERATIONS:
        return OPERATIONS[item]
    if isinstance(item, dict) and item.get("op") == "template":
        fields(item, "op value", key)
        template = text(item.get("value"), key + ".value", 1, 1024)
        require(template.count("{input}") == 1, f"{key} 模板需要恰好一个 {{input}}")
        return lambda s: template.replace("{input}", s, 1)
    if isinstance(item, dict) and item.get("op") == "replace":
        fields(item, "op from to", key)
        old = text(item.get("from"), key + ".from", 1, 128)
        new = text(item.get("to"), key + ".to", 0, 256)

        def replace(s):
            growth = len(new.encode()) - len(old.encode())
            require(len(s.encode()) + s.count(old) * growth <= 65536, f"{key} 替换结果过长")
            return s.replace(old, new)

        return replace
    raise ValueError(f"{key} 不支持该操作")


def validate(data):
    fields(data, "schema id version name description aliases icon steps prompt capability example", "插件")
    require(type(data.get("schema")) is int and data["schema"] == 1, "schema 必须是整数 1")
    slug = text(data.get("id"), "id", 3, 64)
    require("." in slug and not slug.startswith(("system.", "snapling."))
            and all(re.fullmatch("[a-z0-9-]+", part) and part.strip("-") == part
                    for part in slug.split(".")), "id 需为小写分段标识，如 studio.clean-text")
    version = text(data.get("version"), "version", 5, 20).split(".")
    require(len(version) == 3 and all(re.fullmatch("0|[1-9][0-9]*", n) and int(n) < 2**32
                                     for n in version), "version 需为三段无前导零的数字，如 1.0.0")
    name = text(data.get("name"), "name", 1, 24, label=True)
    text(data.get("description"), "description", 1, 72, label=True)
    aliases = data.get("aliases")
    require(isinstance(aliases, list) and len(aliases) <= 12, "aliases 需为最多 12 项的数组")
    used = RESERVED.copy()
    for i, word in enumerate([name, *aliases]):
        if i:
            text(word, f"aliases[{i - 1}]", 1, 32, label=True)
        require(word.lower() not in used, f"名称或别名 {word!r} 重复或已由轻划使用")
        used.add(word.lower())
    require(data.get("icon") in ICONS, "icon 可用值为 " + ", ".join(ICONS))
    require(len(data.keys() & {"steps", "prompt", "capability"}) == 1,
            "steps、prompt 与 capability 必须且只能选择一种")
    if "capability" in data:
        require(data["capability"] == "lan-transfer", "仅支持 lan-transfer 宿主能力")
        require("example" not in data, "宿主能力插件不能包含 example")
        return "局域网传文件声明检查通过，未启动共享"
    if "prompt" in data:
        require(text(data["prompt"], "prompt", 1, 2048).strip(), "prompt 不能为空白")
        require("example" not in data, "模型插件不能包含 example")
        return "模型指令检查通过，未发起请求"
    steps = data["steps"]
    require(isinstance(steps, list) and 1 <= len(steps) <= 16, "steps 需要 1 至 16 项")
    operations = [step(item, i) for i, item in enumerate(steps)]
    if "example" not in data:
        return "本地步骤检查通过，未提供 example"
    example = data["example"]
    fields(example, "input output", "example")
    result = text(example.get("input"), "example.input", 1, 4096)
    expected = text(example.get("output"), "example.output", 0, 16384)
    for i, operation in enumerate(operations):
        try:
            result = text(operation(result), "结果", 0, 16384)
        except ValueError as exc:
            raise ValueError(f"example 在 steps[{i}] 失败，{exc}") from exc
    require(result == expected, "example.output 与实际输出不一致")
    return "本地步骤和 example 测试通过"


def main():
    parser = argparse.ArgumentParser(description="检查并生成轻划 .snapling 插件")
    parser.add_argument("manifest", type=Path, help="UTF-8 JSON 清单或插件文件")
    parser.add_argument("-o", "--output", type=Path, help="输出位置，默认为源文件同目录的 <id>.snapling")
    parser.add_argument("--check", action="store_true", help="仅检查，不写文件")
    args = parser.parse_args()
    try:
        require(args.manifest.is_file(), "输入路径需要指向普通文件")
        with args.manifest.open("rb") as src:
            raw = src.read(LIMIT + 1)
        require(len(raw) <= LIMIT, "输入文件不能超过 32 KiB")
        data = json.loads(raw.decode("utf-8-sig"), object_pairs_hook=unique,
                          parse_constant=invalid_number)
        status = validate(data)
        payload = json.dumps(data, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
        require(len(payload) <= LIMIT, "插件不能超过 32 KiB")
        if args.check:
            print(f"{data['id']} {data['version']}  {status}")
            return
        output = args.output or args.manifest.with_name(data["id"] + ".snapling")
        require(output.suffix.lower() == ".snapling", "输出文件应以 .snapling 结尾")
        require(output.resolve() != args.manifest.resolve(), "请指定另一个输出文件或使用 --check")
        tmp = tempfile.NamedTemporaryFile(dir=output.parent, delete=False)
        try:
            with tmp:
                tmp.write(payload)
            Path(tmp.name).replace(output)
        finally:
            Path(tmp.name).unlink(missing_ok=True)
        print(f"{status}，已生成 {output}（{len(payload)} 字节）")
    except (OSError, ValueError, RecursionError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8", errors="backslashreplace")
    main()
