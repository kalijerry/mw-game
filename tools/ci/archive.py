"""按编号保存协作记录。只在整轮读取成功后更新索引，提交由工作流负责。"""
import argparse
import json
import os
import subprocess
import time
from datetime import datetime, timedelta, timezone
from pathlib import Path
from urllib.parse import urlencode

REPO = os.environ["SOURCE_REPO"]
FOLDERS = ("issues", "pull-requests", "reviews", "sub-issues", "comments/issues",
           "comments/reviews", "milestones", "labels", "releases")


def api(endpoint, data=None):
    cmd = ["gh", "api", endpoint]
    if data:
        cmd += ["--input", "-"]
    for attempt in range(4):
        result = subprocess.run(cmd, input=json.dumps(data).encode() if data else None,
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if not result.returncode:
            value = json.loads(result.stdout)
            if not data or not value.get("errors"):
                return value
        time.sleep(2 ** attempt)
    raise RuntimeError(f"读取失败，保留原备份：{endpoint}")


def pages(path, **params):
    page = 1
    while True:
        query = urlencode(dict(params, per_page=100, page=page))
        rows = api(f"repos/{REPO}/{path}?{query}")
        if not isinstance(rows, list):
            raise ValueError(path)
        yield from rows
        if len(rows) < 100:
            return
        page += 1


def reviews(numbers, cursor=None):
    """批量读取，超出一页的评审单独续取。"""
    owner, name = REPO.split("/")
    fields = """
      pageInfo { hasNextPage endCursor }
      nodes { id databaseId author { login } authorAssociation body state url
              submittedAt createdAt updatedAt commit { oid } }
    """
    parts = [f"p{n}:pullRequest(number:{n}){{reviews(first:50,after:$after){{{fields}}}}}"
             for n in numbers]
    query = ("query($owner:String!,$name:String!,$after:String){"
             "repository(owner:$owner,name:$name){" + " ".join(parts) + "}}")
    variables = dict(owner=owner, name=name, after=cursor)
    rows = api("graphql", dict(query=query, variables=variables))["data"]["repository"]
    for n in numbers:
        conn = rows[f"p{n}"]["reviews"]
        items = conn["nodes"]
        info = conn["pageInfo"]
        if info["hasNextPage"]:
            items.extend(next(reviews([n], info["endCursor"]))[1])
        yield n, items


class Archive:
    def __init__(self, root, full):
        self.root = root.resolve()
        if any(p.is_symlink() for p in self.root.rglob("*") if ".git" not in p.parts):
            raise ValueError("备份目录不允许符号链接")
        self.index = self.root / "index.json"
        old = json.loads(self.index.read_bytes()) if self.index.exists() else {}
        if old and (old["repository"] != REPO or old["version"] != 1):
            raise ValueError("备份来源或格式不匹配")
        now = datetime.now(timezone.utc).replace(microsecond=0)
        self.started = now.isoformat().replace("+00:00", "Z")
        self.since = None
        last_full = old.get("last_full", self.started)
        self.last_full = self.started
        if old and not full and now - datetime.fromisoformat(last_full.replace("Z", "+00:00")) < timedelta(days=7):
            self.last_full = last_full
            stamp = datetime.fromisoformat(old["checkpoint"].replace("Z", "+00:00"))
            self.since = (stamp - timedelta(minutes=10)).isoformat().replace("+00:00", "Z")
        self.changed = False
        self.seen = set()

    def put(self, folder, number, value):
        path = self.root / folder / f"{int(number):06d}.json"
        self.seen.add(path)
        data = (json.dumps(value, ensure_ascii=False, sort_keys=True, indent=2) + "\n").encode()
        if not path.exists() or path.read_bytes() != data:
            path.parent.mkdir(exist_ok=True, parents=True)
            path.write_bytes(data)
            self.changed = True

    def collect(self):
        delta = dict(since=self.since) if self.since else {}
        for row in pages("issues", state="all", sort="created", direction="asc", **delta):
            if "pull_request" in row:
                continue
            n = row["number"]
            self.put("issues", n, row)
            children = []
            if row["sub_issues_summary"]["total"]:
                children = list(pages(f"issues/{n}/sub_issues"))
            self.put("sub-issues", n, [dict(number=c["number"], url=c["html_url"]) for c in children])

        changed = []
        for row in pages("pulls", state="all", sort="updated" if self.since else "created",
                         direction="desc" if self.since else "asc"):
            if self.since and row["updated_at"] < self.since:
                break
            n = row["number"]
            # 仓库统计随时会变，保留分支来源和提交号。
            for side in ("head", "base"):
                repo = row[side].get("repo")
                if repo:
                    row[side]["repo"] = {k: repo[k] for k in ("id", "full_name", "html_url")}
            self.put("pull-requests", n, row)
            changed.append(n)
        for start in range(0, len(changed), 50):
            for n, items in reviews(changed[start:start + 50]):
                self.put("reviews", n, items)

        for path, folder in (("issues/comments", "comments/issues"),
                             ("pulls/comments", "comments/reviews")):
            for row in pages(path, sort="created", direction="asc", **delta):
                self.put(folder, row["id"], row)
        for folder in ("labels", "milestones", "releases"):
            params = {"state": "all"} if folder == "milestones" else {}
            for row in pages(folder, **params):
                self.put(folder, row["id"], row)

    def finish(self):
        counts = {}
        for folder in FOLDERS:
            files = set((self.root / folder).glob("*.json"))
            if not self.since or folder in ("labels", "milestones", "releases"):
                for path in files - self.seen:
                    if path.stem.isdecimal():
                        path.unlink()
                        self.changed = True
                        files.remove(path)
            counts[folder] = len(files)
        if self.changed or not self.index.exists():
            index = dict(version=1, repository=REPO, checkpoint=self.started,
                         last_full=self.last_full, counts=counts)
            self.index.write_text(json.dumps(index, indent=2) + "\n", encoding="utf-8")
        print(counts)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("destination", type=Path)
    parser.add_argument("--full", action="store_true")
    args = parser.parse_args()
    backup = Archive(args.destination, args.full)
    backup.collect()
    backup.finish()
