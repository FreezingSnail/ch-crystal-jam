#include <cassert>
#include <chrono>
#include <cstring>
#include <iostream>
#include <string>
#include "levels.hpp"
int main(){
    uint8_t board[900];
    levels::Info info;
    unsigned w,h,e,n=0;
    std::string s;
    const auto pack=levels::packData();
    while(std::cin>>w>>h>>e>>s){
        assert(levels::decode(pack,levels::packSize(),n+1,n,board,900,info));
        assert(info.width==w && info.height==h && info.energy==e && info.cells==s.size());
        assert(info.start==s.find('@'));
        for(unsigned i=0;i<s.size();++i){
            const char* tiles="@>d#srga.+otqw";
            assert(board[i]==(s[i]=='@'?8:std::strchr(tiles,s[i])-tiles));
        }
        assert(!levels::decode(pack,levels::packSize(),n+1,n,board,w*h-1,info));
        ++n;
    }
    assert(!levels::decode(pack,levels::packSize()-1,n,n-1,board,900,info));
    auto start=std::chrono::steady_clock::now();
    volatile unsigned check=0;
    for(unsigned i=0;i<100000;i++){
        assert(levels::decode(pack,levels::packSize(),n,i%n,board,900,info));
        check+=board[i%info.cells];
    }
    auto elapsed=std::chrono::steady_clock::now()-start;
    std::cout<<n<<" verified, host ns/decode "<<std::chrono::duration_cast<std::chrono::nanoseconds>(elapsed).count()/100000<<" checksum "<<check<<"\n";
}
