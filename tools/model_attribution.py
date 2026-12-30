"""识别建模原件中自动记录的工具来源。"""

from hashlib import sha256
import json
import re

# 只登记实际写出的完整字段值摘要，未知工具名或附加文字照常检查。
MODEL_AGENT_CREDITS = frozenset({
    "57de4cf40144bdf7d00010f2f5557a7d642c2b9705309bfade167dd313e2ca93",
    "ea0e801a2b7fb8a58a5b6bcd026d758b45b12db4909bca2441a73230136fb95d",
})
DISCLOSURE = re.compile(r'\n\t"ai_used": true,\n\t"ai_agents": "([^"\\\r\n]+)"\n}\n?\Z')


def unique_fields(pairs):
    fields = dict(pairs)
    if len(fields) != len(pairs):
        raise ValueError("重复的模型字段")
    return fields


def invalid_constant(value):
    raise ValueError("无效的模型数值 " + value)


def without_model_attribution(text):
    """仅从送检文本中略过可核实的专用值，保留字段与原始行号。"""
    credit = DISCLOSURE.search(text)
    if credit is None or sha256(credit[1].encode()).hexdigest() not in MODEL_AGENT_CREDITS:
        return text
    try:
        fields = json.loads(text, object_pairs_hook=unique_fields, parse_constant=invalid_constant)
    except (ValueError, RecursionError):
        return text
    # 尾部两行必须与合法模型的根级记录相符，且不得混入同一行的其他字段。
    meta = fields.get("meta")
    if (fields.get("ai_agents") == credit[1] and fields.get("ai_used") is True and isinstance(meta, dict)
            and meta.get("format_version") == "5.0" and meta.get("model_format") == "free"
            and isinstance(fields.get("elements"), list)):
        return text[:credit.start(1)] + text[credit.end(1):]
    return text
