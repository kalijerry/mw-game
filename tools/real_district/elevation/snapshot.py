"""在线获取范围受限的快照，离线核对查询范围、完整页和摘要。"""
from datetime import datetime, timezone
from hashlib import sha256
import json
from urllib.request import Request, urlopen

from .providers import PAGE, query


MAX_BYTES = 12_000_000
MAX_PAGES = 8


def page_size(page):
    if page.get('type') != 'FeatureCollection' or not isinstance(page.get('features'), list):
        raise ValueError('独立来源未返回要素集合')
    return len(page['features'])


def finished(page, offset):
    size = page_size(page)
    if size > PAGE or (size == 0 and page.get('exceededTransferLimit')):
        raise ValueError('独立来源分页不一致')
    if type(page.get('numberMatched')) is int:
        if page['numberMatched'] < offset + size or (not size and page['numberMatched'] > offset):
            raise ValueError('独立来源数量不一致')
        return offset + size == page['numberMatched']
    return not page.get('exceededTransferLimit') and size < PAGE


def fetch(region, center):
    pages, offset = [], 0
    for _ in range(MAX_PAGES):
        url = query(region, center, offset)
        request = Request(url, headers={'User-Agent': 'mw-game-district-elevation/1.0'})
        with urlopen(request, timeout=40) as response:
            raw = response.read(MAX_BYTES + 1)
        if not 0 < len(raw) <= MAX_BYTES:
            raise ValueError('独立来源查询响应超出大小范围')
        page = json.loads(raw)
        pages.append(dict(url=url, sha256=sha256(raw).hexdigest(), body=raw.decode('utf-8')))
        if finished(page, offset):
            return dict(schema=1, region=region, center=list(center),
                        retrieved_utc=datetime.now(timezone.utc).isoformat(), pages=pages)
        offset += page_size(page)
    raise ValueError('独立来源分页超出小窗预期')


def read(snapshot, region, center):
    if (snapshot.get('schema') != 1 or snapshot.get('region') != region
            or snapshot.get('center') != list(center)):
        raise ValueError('独立来源快照与街区不符')
    offset, pages = 0, []
    for row in snapshot['pages']:
        raw = row['body'].encode('utf-8')
        if (len(pages) >= MAX_PAGES or not 0 < len(raw) <= MAX_BYTES
                or row['url'] != query(region, center, offset)
                or row['sha256'] != sha256(raw).hexdigest()
                or pages and finished(pages[-1], offset - page_size(pages[-1]))):
            raise ValueError('独立来源快照的页、查询位置或摘要不符')
        page = json.loads(raw)
        pages.append(page)
        offset += page_size(page)
    if not pages or not finished(pages[-1], offset - page_size(pages[-1])):
        raise ValueError('独立来源快照缺少末页')
    if not any(page_size(page) for page in pages):
        raise ValueError('独立来源快照在查询区域无覆盖')
    return pages
