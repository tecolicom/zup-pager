#!/usr/bin/env perl
# Make data/column.jsonl: the output of the ansicolumn command.
# usage: gen-column.pl path/to/ANSI-Tools > data/column.jsonl
#
# Each case runs ansicolumn of ANSI-Tools in data/column-input, without
# the user's settings and without a controlling terminal (the size of
# the terminal is then 80x24).
use v5.26;
use warnings;
use utf8;
no warnings "qw";
use Cwd qw(abs_path);
use File::Basename qw(dirname);
use IPC::Open3;
use Symbol qw(gensym);
use JSON::PP;
use Encode ();

my $here  = dirname(dirname(abs_path($0)));
my $tools = abs_path(shift(@ARGV) // die "usage: $0 path/to/ANSI-Tools\n");
my $lib   = "$tools/App-ansicolumn/lib";
our @command = ($^X, "-I$lib", "$tools/App-ansicolumn/script/ansicolumn");
my $version = do {
    open my $fh, '-|', $^X, "-I$lib", '-MApp::ansicolumn', '-e', 'print App::ansicolumn->VERSION' or die;
    local $/; <$fh>;
};

delete @ENV{grep /^(?:ANSICOLOR|NUP|LESS)|^(?:COLORTERM|NO_COLOR|TERM_BGCOLOR|COLUMNS|LINES)$/, keys %ENV};
$ENV{GETOPTEX_NO_USER_SETTINGS} = 1;

my $json = JSON::PP->new->ascii->canonical;
say $json->encode({ meta => { perl => sprintf('%vd', $^V),
			      modules => { 'App::ansicolumn' => $version } } });

chdir "$here/data/column-input" or die "column-input: $!";

my @doc = ([ 'yamanashi.txt' ], [ 'en.txt' ]);
my $nup = [ qw(--bs=heavy-box --cm=BORDER=L13 -DBP --height=24 --filename), '--label', 'S= %n/%N ' ];
my @cases = (
    [ plain => [ '-w80' ] ],
    [ doc => [ qw(-D -w80 -C2) ] ],
    [ 'doc-border' => [ qw(-DB -w80 -C2) ] ],
    [ 'doc-page' => [ qw(-DBP20 -w100 -C2) ] ],
    [ nup => [ @$nup, qw(-w160 -C1) ] ],
    [ nup2col => [ @$nup, qw(-w170 -C2) ] ],
    [ nopage => [ qw(--bs=heavy-box -DB -w160 -C2 --no-page --filename) ] ],
    [ single => [ qw(--bs=none --inset=0 -DB -w80 -C1 --no-page) ] ],
    (map { [ styles => [ qw(-DBP20 -w100 -C2), "--bs=$_" ] ] }
     qw(box frame:cb round-box hline vbar line ascii-frame inner-box none)),
    [ inset => [ qw(-DBP20 -w100 -C2 --inset=0) ] ],
    [ inset => [ qw(-DBP20 -w100 -C2 --inset=2,0) ] ],
    [ fillup => [ qw(-DBP20 -w100 -C2 --fillup=page --fillup-str=~) ] ],
    [ fillup => [ qw(-DBP20 -w100 -C2 --fillup=none) ] ],
    [ labels => [ qw(-DBP20 -w100 -C3 --label NW=%f --label N=%n --label NE=%p/%P),
		  qw(--label SW=%F --label SE=%L%R --mark LEFT=<<) ] ],
    [ labels => [ qw(-DBP20 -w100 -C3), '--page-label', 'S=[%p]' ] ],
    [ labels => [ qw(-DBP20 -w100 -C3 --label N=%n@0) ] ],
    (map { [ runin => [ qw(-D -w60), @$_ ] ] }
     [ qw(--runin=4 --runout=4) ], [ '--runlen=0' ], [ '--linebreak=none' ],
     [ '--boundary=space' ], [ '--ls=truncate' ], [ '--ls=wordwrap' ], [ '--ls=none' ]),
    [ tab => [ qw(-w80 --tabstop=4) ], [ [ 'code.pl' ] ] ],
    [ tab => [ qw(-w80 --tabstyle=bar) ], [ [ 'code.pl' ] ] ],
    [ tab => [ qw(-w80 --tabhead=MIDDLE-DOT --tabspace=SPACE) ], [ [ 'code.pl' ] ] ],
    [ 'width-rpn' => [ qw(-w 160 -C 40/) ] ],
    [ 'width-rpn' => [ qw(-DP -w160 -C 85/,DUP,1,GE,EXCH,1,IF --height=20) ] ],
    [ 'width-rpn' => [ qw(-DP -w=2/ --height=2/) ] ],
    [ 'pane-width' => [ qw(-D -w160 -S40) ] ],
    [ 'pane-width' => [ qw(-D -w160 -S40 -W) ] ],
    [ parallel => [ qw(-V -w120) ], [ [ qw(yamanashi.txt en.txt) ] ] ],
    [ parallel => [ qw(-V -w120 --filename) ], [ [ qw(yamanashi.txt en.txt) ] ] ],
    [ parallel => [ qw(-VB -w120), '--label', 'NW= %n @1' ], [ [ qw(yamanashi.txt en.txt) ] ] ],
    [ parallel => [ qw(-V -w120 -C2) ], [ [ qw(yamanashi.txt en.txt code.pl) ] ] ],
    [ formfeed => [ qw(-DBP10 -w80 -C2) ], [ [ 'ff.txt' ] ] ],
    [ formfeed => [ qw(-DBP10 -w80 -C2 --no-pagebreak) ], [ [ 'ff.txt' ] ] ],
    [ color => [ qw(-DBP20 -w100 -C2) ], [ [ 'color.txt' ] ] ],
    [ color => [ qw(-DBP20 -w100 -C2 --cm=TEXT=R,BORDER=B,BORDER_LABEL=Y --label N=%n) ], [ [ 'color.txt' ] ] ],
    [ board => [ qw(-DBP20 -w100 -C2 --white-board) ] ],
    [ board => [ qw(-DBP20 -w100 -C2 --green-board) ] ],
    [ ambiguous => [ qw(-D -w40 --ambiguous=wide) ], [ [ 'yamanashi.txt' ] ] ],
    [ ws => [ qw(-DBP12 -w80 -C2 --white-space) ] ],
    [ ws => [ qw(-DBP12 -w80 -C2 --no-isolation) ] ],
    [ 'ignore-empty' => [ qw(-I -w80) ], [ [ 'empty.txt' ], [ 'en.txt' ], [ qw(empty.txt en.txt) ] ] ],
    [ empty => [ qw(-DBP -w80 -C2 --height=10) ], [ [ 'empty.txt' ], [ 'ffonly.txt' ] ] ],
    [ narrow => [ qw(-DB -w5) ], [ [ 'yamanashi.txt' ] ] ],
    [ narrow => [ qw(-DBP --height=1 -w80) ], [ [ 'yamanashi.txt' ] ] ],
    [ narrow => [ qw(-DB -w8 -C2 --runin=0) ], [ [ "yamanashi.txt" ] ] ],
    # the names of the files in the text
    (map { [ file => [ qw(-w40 -C2 -P5 --border=box), @$_ ], [ [ 'names.txt' ] ] ] }
     [ '--label', 'NW=<%F>' ], [ '--pages', '--label', 'NW=<%f>' ],
     [ '--pages', '-V', '--label', 'NW=<%f>' ], [ '--pages', '-V', '--filename' ]),
    # the files above and below, one after another
    (map { [ neighbor => [ qw(-DBP10 -w60 -C2 --mark UP=^ --mark UP_END=T --mark DOWN=v --mark DOWN_END=B), @$_ ],
	     [ [ qw(en.txt empty.txt color.txt) ] ] ] }
     [ '--no-parallel', '--label', 'NW=<%U%f%D>' ], [ '--no-parallel', '--page-label', 'NW=<%U%f%D>' ],
     [ '-V', '--label', 'NW=<%U%f%D>' ]),
    # names too long for the pane
    (map { [ 'long-name' => [ qw(-w40 -C2 -P5 --border=box --pages), @$_ ], [ [ 'long-names.txt' ] ] ] }
     [ '-V', '--label', 'NW= %f @1', '--label', 'NE= %n/%N @1' ],
     [ '-V', '--label', 'NW= %F @1', '--label', 'NE= %n/%N @1' ],
     [ '-V', '--label', 'NW= %f @1' ], [ '-V', '--label', 'NW=%f', '--label', 'S=%F' ],
     [ '-V', '--label', 'NW=%f', '--label', 'NE=%F' ], [ '-V', '--label', 'N=%f%n' ],
     [ '--page-label', 'NW= %f @1', '--page-label', 'NE= %p @1' ]),
    # -V with -P: the columns of the files are divided into pages
    (map { [ 'parallel-pages' => [ qw(-V -P10 -w120), @$_ ], [ [ qw(en.txt empty.txt color.txt) ] ] ] }
     [ '--no-filename', '--bs=box', '--label', 'NW= %U%f%D ', '--label', 'NE= %L%n/%N%R ', '--label', 'S=%p/%P' ],
     [ '--no-filename', '-C2', '--bs=box', '--label', 'NW= %U%f%D ', '--label', 'NE= %L%n/%N%R ' ],
     [ qw(-C2 --filename) ], [ qw(-C2 --fillup=page --fillup-str=~) ], [ qw(--fillup=none --bs=none) ],
     [ qw(--no-filename --bs=heavy-box --page-label), 'NW= %U%F%D ', '--page-label', 'SE=%p/%P %n/%N' ],
     [ '--no-page', '--label', 'NE=%n/%N' ]),
    [ 'parallel-pages' => [ qw(-V -P8 -w100 --label NE=%n/%N) ], [ [ qw(ff.txt ffonly.txt) ], [ 'ff.txt' ] ] ],
    [ 'parallel-pages' => [ qw(-V -P8 -w100 --label NE=%n/%N --no-pagebreak) ], [ [ qw(ff.txt ffonly.txt) ] ] ],
    [ 'parallel-pages' => [ qw(-DV -P8 -w100) ], [ [ qw(en.txt yamanashi.txt) ] ] ],
    [ 'parallel-pages' => [ qw(-DV -P2 -w100) ], [ [ qw(en.txt yamanashi.txt) ] ] ],
    [ 'parallel-pages' => [ qw(-DV --height=8 -w100) ], [ [ qw(en.txt yamanashi.txt) ] ] ],
    [ 'parallel-pages' => [ qw(-V -P17 -w80 -C4 --bs=hline --label S=%U%f%D --page-label S=%U%f%D) ],
      [ [ qw(ffonly.txt empty.txt color.txt yamanashi.txt) ] ] ],
    # a name of --page-label by the labels of the panes
    (map { [ 'label-room' => [ qw(-w80 -C2 -P5 --border=box --pages --page-label), 'NW= %F @1', @$_ ], [ [ 'long-names.txt' ] ] ] }
     [ '--label', 'NE= %n/%N @1' ], [ '--label', 'N=%n', '--label', 'NE= %L%n/%N%R @1' ],
     [ '--label', 'SE= %n' ], [ '--label', 'NW=%n' ]),
    [ unknown => [ qw(--bs=nosuch -B -w80) ], [ [ 'yamanashi.txt' ] ] ],
    [ unknown => [ qw(--mark NOSUCH=x -w80) ], [ [ 'yamanashi.txt' ] ] ],
    [ stdin => [ qw(-D -w80 -) ], [ [] ], 'en.txt' ],
    [ stdin => [ qw(-D -w80) ], [ [] ], 'en.txt' ],
    );

sub run {
    my($args, $files, $stdin) = @_;
    open my $in, '<', $stdin // '/dev/null' or die "$stdin: $!";
    # setsid: no controlling terminal, so that /dev/tty cannot be opened
    my $pid = open3(my $wtr, my $out, my $err = gensym,
		    $^X, '-MPOSIX', '-e', 'POSIX::setsid(); exec @ARGV or die', @command, @$args, @$files);
    print $wtr do { local $/; <$in> };
    close $wtr;
    my($o, $e) = do { local $/; (scalar <$out>, scalar <$err>) };
    waitpid $pid, 0;
    # The status of die is the errno left at that time, or 255: it is not
    # a part of the interface.
    ($? ? 255 : 0, $o // '', $e // '');
}

my %count;
for (@cases) {
    my($case, $args, $inputs, $stdin) = @$_;
    for my $files (@{ $inputs // \@doc }) {
	my($status, $out, $err) = run($args, $files, $stdin);
	my %rec = (id => sprintf("col:%s#%d", $case, $count{$case}++),
		   args => $args, files => $files, env => {}, status => $status);
	$rec{stdin} = $stdin if defined $stdin;
	$rec{out} = Encode::decode('UTF-8', $out);
	# without the place of the tools here
	$rec{stderr} = Encode::decode('UTF-8', $err) =~ s{\Q$tools\E/}{ANSI-Tools/}gr if $status;
	say $json->encode(\%rec);
    }
}

# data/nup-default.out: the default layout of the nup command in PATH
# (App::nup), in 170x24 without a terminal, for the test of nup2
{
    local $ENV{COLUMNS} = 170;
    local $ENV{LINES}   = 24;
    local @command = ('nup');
    my($status, $out, $err) = run([ qw(--no-pager --no-highlight) ], [ 'en.txt' ]);
    $status == 0 or die "nup: $err";
    open my $fh, '>', "$here/data/nup-default.out" or die "nup-default.out: $!";
    print $fh $out;
}
