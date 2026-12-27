#!/usr/bin/env python3
"""Reject fixup commits entering protected branches on push.

Autosquash discipline guard for the pre-push stage: commits whose
subject starts with ``fixup!``, ``squash!``, or ``amend!`` must be
folded before they reach ``master`` or a ``release-*`` branch. In
the ordinary old..new case the check is range-scoped to the
commits a push introduces, so fixup commits already present in
remote history never retrigger it there (synthesized ranges below
can revisit merged side history and report them again). Tags and
non-protected branches are exempt: stacks legitimately live
unsquashed on feature and review branches until final approval.

Push ref updates arrive two ways. Run as a regular pre-commit hook
(the supported managed configuration), this script reads the
``PRE_COMMIT_*`` environment pre-commit sets and judges the update
pre-commit presents, with these stated limits: an ordinary update
to an existing protected ref whose old object is locally known
checks old..new; later updates in a multi-ref push are unexamined;
deletions are ignorable. Creations and updates whose old object
is locally missing may be unpresented; presented with a
synthesized FROM/TO range (pre-commit computes the from-ref from
the first unpublished commit, a range that can revisit merged
side history and report already-protected fixups again); or
presented root-introducing style with ref names but no FROM/TO
range at all, in which case the local ref is resolved and checked
over the protected-history baseline.
That presented-update contract is the guarantee: ordinary
presented single-ref protection, not blanket enforcement over
every protected-branch push. Run directly as a git pre-push hook
(available for native installs, not a template-managed
configuration), it reads the standard ref-update lines from stdin
and checks every line.

For ref creations (zero old value), the baseline excludes only
history already reachable from protected remote branches (``master``
and ``release-*`` tracking refs). Commits reachable only from exempt
review refs therefore cannot be grandfathered into protected
history.
"""

import os as _os
import subprocess as _subprocess
import sys as _sys

_PREFIXES: tuple[ str, ... ] = ( 'fixup!', 'squash!', 'amend!' )
_REF_FIELDS = 4
_ZERO = '0' * 40


def is_zero_sha( sha: str ) -> bool:
    ''' Reports whether a ref update carries the all-zero object id. '''
    return not sha.strip( '0' )


def is_protected( remote_ref: str ) -> bool:
    ''' Reports whether a remote ref is a protected branch. '''
    if not remote_ref.startswith( 'refs/heads/' ):
        return False
    branch = remote_ref.removeprefix( 'refs/heads/' )
    return branch == 'master' or branch.startswith( 'release-' )


def run_git( arguments: list[ str ] ) -> str:
    ''' Runs a git command; any failure refuses the push loudly. '''
    argv = [ 'git', *arguments ]
    proc = _subprocess.run(  # noqa: S603 — fixed argv, no shell
        argv,
        capture_output = True,
        text = True,
        check = False,
    )
    if proc.returncode != 0:
        print(
            f"check-fixup-push: git {' '.join( arguments )} failed: "
            f"{proc.stderr.strip( )}",
            file = _sys.stderr,
        )
        raise SystemExit( 1 )
    return proc.stdout


def protected_baseline_args( ) -> list[ str ]:
    ''' Builds rev-list exclusions for already-protected history. '''
    refs = run_git(
        [ 'for-each-ref', '--format=%(refname)', 'refs/remotes/' ]
    )
    protected: list[ str ] = [ ]
    for ref in refs.splitlines( ):
        if not ref.strip( ):
            continue
        tracking = ref.removeprefix( 'refs/remotes/' )
        branch = tracking.split( '/', 1 )[ -1 ] if '/' in tracking else ''
        if branch == 'master' or branch.startswith( 'release-' ):
            protected.append( ref.strip( ) )
    return [ '--not', *protected ] if protected else [ ]


def pushed_commits( local_sha: str, remote_sha: str ) -> list[ str ]:
    ''' Lists the commits a single ref update introduces. '''
    if is_zero_sha( remote_sha ):
        arguments = [ 'rev-list', local_sha, *protected_baseline_args( ) ]
    else:
        arguments = [ 'rev-list', f'{remote_sha}..{local_sha}' ]
    output = run_git( arguments )
    return [ line for line in output.splitlines( ) if line.strip( ) ]


def env_updates( ) -> list[ tuple[ str, str, str, str ] ]:
    ''' Reads the single ref update pre-commit presents via the env. '''
    remote_ref = _os.environ.get( 'PRE_COMMIT_REMOTE_BRANCH', '' )
    if not remote_ref:
        return [ ]
    local_ref = _os.environ.get( 'PRE_COMMIT_LOCAL_BRANCH', '' )
    local_sha = _os.environ.get( 'PRE_COMMIT_TO_REF', '' )
    if not local_sha and local_ref:
        local_sha = run_git( [ 'rev-parse', local_ref ] ).strip( )
    remote_sha = _os.environ.get( 'PRE_COMMIT_FROM_REF', _ZERO )
    return [ ( local_ref, local_sha, remote_ref, remote_sha ) ]


def stdin_updates( ) -> list[ tuple[ str, str, str, str ] ]:
    ''' Parses standard pre-push ref-update lines from stdin. '''
    updates: list[ tuple[ str, str, str, str ] ] = [ ]
    for line in _sys.stdin:
        parts = line.split( )
        if len( parts ) == _REF_FIELDS:
            updates.append(
                ( parts[ 0 ], parts[ 1 ], parts[ 2 ], parts[ 3 ] ) )
    return updates


def find_offenders( ) -> list[ tuple[ str, str ] ]:
    ''' Collects (remote ref, subject) pairs offending in the push. '''
    offenders: list[ tuple[ str, str ] ] = [ ]
    for _lref, local_sha, remote_ref, remote_sha in (
        env_updates( ) or stdin_updates( )
    ):
        if is_zero_sha( local_sha ) or not is_protected( remote_ref ):
            continue
        for sha in pushed_commits( local_sha, remote_sha ):
            subject = run_git( [ 'show', '-s', '--format=%s', sha ] ).strip( )
            if subject.startswith( _PREFIXES ):
                offenders.append( ( remote_ref, subject ) )
    return offenders


def main( ) -> int:
    ''' Reports offenders and refuses when any were introduced. '''
    offenders = find_offenders( )
    if not offenders:
        return 0
    print(
        'check-fixup-push: refusing to push fixup commits to protected '
        'branches:',
        file = _sys.stderr,
    )
    for remote_ref, subject in offenders:
        print( f'  {remote_ref}: {subject}', file = _sys.stderr )
    print(
        'Fold them first (git rebase -i --autosquash <base>), then push '
        'again.',
        file = _sys.stderr,
    )
    return 1


if __name__ == '__main__':
    _sys.exit( main( ) )
