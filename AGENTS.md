# AGENTS

## 주석 작성 금지

- 모든 코드 파일(.cs, .rs, .xaml, .csproj, .ps1, .py, .yml, .html, .js, .css)에서는 주석을 작성하지 않는다. (//, /* */, ///, #, <!-- -->, <# #> 등 전부 금지)
- 의도가 필요하면 코드의 이름과 구조로 드러낸다. 문서가 필요하면 .md로 작성한다.
- 커밋 전 `python tools/check_comments.py`를 실행해 주석이 없는지 확인한다. Git pre-commit 훅도 같은 검사를 자동 실행한다.
- 예외는 지정하지 않는다.
